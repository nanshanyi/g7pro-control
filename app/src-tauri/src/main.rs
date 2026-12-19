#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewWindow,
};

mod ddc;

/// 托盘图标：32x32 黑色 alpha 模板图（RGBA，由 scripts/make-icons.swift 生成）
#[cfg(target_os = "macos")]
const TRAY_RGBA: &[u8] = include_bytes!("../icons/tray.rgba");
#[cfg(not(target_os = "macos"))]
const TRAY_RGBA: &[u8] = include_bytes!("../icons/tray-win.rgba");

static PANEL_GENERATION: AtomicU64 = AtomicU64::new(0);
static TRAY_MOUSE_DOWN: AtomicBool = AtomicBool::new(false);

#[tauri::command]
fn platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
async fn probe() -> ddc::ProbeOut {
    ddc::probe()
}

#[tauri::command]
async fn set_value(id: String, value: i64) -> ddc::SetOut {
    ddc::set(&id, value)
}

#[tauri::command]
fn hide_panel(window: WebviewWindow) {
    PANEL_GENERATION.fetch_add(1, Ordering::SeqCst);
    let _ = window.hide();
}

fn hide_panel_if_unfocused(window: WebviewWindow) {
    let generation = PANEL_GENERATION.load(Ordering::SeqCst);
    // 失焦可能先于同一次托盘点击到达，等点击处理完后再确认是否仍需隐藏。
    tauri::async_runtime::spawn_blocking(move || {
        std::thread::sleep(std::time::Duration::from_millis(75));
        let app = window.app_handle().clone();
        let _ = app.run_on_main_thread(move || {
            if PANEL_GENERATION.load(Ordering::SeqCst) == generation
                && !TRAY_MOUSE_DOWN.load(Ordering::SeqCst)
                && !window.is_focused().unwrap_or(true)
            {
                let _ = window.hide();
            }
        });
    });
}

#[tauri::command]
fn resize_panel(window: WebviewWindow, height: f64) {
    let h = height.clamp(120.0, 680.0);
    let _ = window.set_size(LogicalSize::new(360.0, h));
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Preset {
    name: String,
    values: BTreeMap<String, i64>,
}

/// 预设包含的控制项（应用顺序即此顺序：先色温预设，再亮度/对比度/RGB，最后音量）
const PRESET_IDS: [&str; 8] = [
    "color_temp",
    "luminance",
    "contrast",
    "red",
    "green",
    "blue",
    "volume",
    "mute",
];

fn presets_path(app: &AppHandle) -> PathBuf {
    app.path()
        .app_config_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("presets.json")
}

fn read_presets(path: &PathBuf) -> Vec<Preset> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<Preset>>(&s).ok())
        .unwrap_or_default()
}

fn write_presets(path: &PathBuf, presets: &[Preset]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let data = serde_json::to_string_pretty(presets).map_err(|e| e.to_string())?;
    std::fs::write(path, data).map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_presets(app: AppHandle) -> Vec<Preset> {
    read_presets(&presets_path(&app))
}

#[tauri::command]
async fn save_preset(app: AppHandle, name: String) -> Result<Vec<Preset>, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("预设名不能为空".into());
    }
    let p = ddc::probe();
    if !p.ok {
        return Err(p.error);
    }
    let mut values = BTreeMap::new();
    for id in PRESET_IDS {
        if let Some(c) = p.controls.get(id) {
            values.insert(id.to_string(), c.value);
        }
    }
    if values.is_empty() {
        return Err("当前没有可保存的控制项".into());
    }
    let path = presets_path(&app);
    let mut presets = read_presets(&path);
    presets.retain(|x| x.name != name);
    presets.push(Preset { name, values });
    write_presets(&path, &presets)?;
    Ok(presets)
}

#[tauri::command]
async fn apply_preset(app: AppHandle, name: String) -> Result<Vec<ddc::SetOut>, String> {
    let path = presets_path(&app);
    let presets = read_presets(&path);
    let preset = presets
        .iter()
        .find(|p| p.name == name)
        .ok_or("预设不存在")?;
    let mut results = Vec::new();
    for id in PRESET_IDS {
        if let Some(v) = preset.values.get(id) {
            results.push(ddc::set(id, *v));
        }
    }
    Ok(results)
}

#[tauri::command]
async fn delete_preset(app: AppHandle, name: String) -> Vec<Preset> {
    let path = presets_path(&app);
    let mut presets = read_presets(&path);
    presets.retain(|p| p.name != name);
    let _ = write_presets(&path, &presets);
    presets
}

fn toggle_panel(app: &AppHandle, pos: PhysicalPosition<f64>) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    PANEL_GENERATION.fetch_add(1, Ordering::SeqCst);
    if win.is_visible().unwrap_or(false) {
        let _ = win.hide();
        return;
    }
    let size = win
        .inner_size()
        .unwrap_or(tauri::PhysicalSize::new(360, 520));
    let w = size.width as f64;
    let h = size.height as f64;

    // 按托盘点击位置找到所在显示器，面板弹在该显示器范围内（多屏时不能只按宽高钳制）
    let bounds = app
        .available_monitors()
        .unwrap_or_default()
        .into_iter()
        .find(|m| {
            let p = m.position();
            let s = m.size();
            pos.x >= p.x as f64
                && pos.x < (p.x as f64 + s.width as f64)
                && pos.y >= p.y as f64
                && pos.y < (p.y as f64 + s.height as f64)
        })
        .map(|m| (*m.position(), *m.size(), m.scale_factor()))
        .or_else(|| {
            app.primary_monitor()
                .ok()
                .flatten()
                .map(|m| (*m.position(), *m.size(), m.scale_factor()))
        });

    let margin = 6.0;
    let mut x = pos.x - w / 2.0;
    // macOS 面板顶边贴着该屏菜单栏下沿；Windows 弹在托盘上方
    let mut y = if cfg!(target_os = "windows") {
        pos.y - h - 10.0
    } else {
        pos.y
    };
    if let Some((mp, ms, scale)) = bounds {
        let mx = mp.x as f64;
        let my = mp.y as f64;
        let mw = ms.width as f64;
        let mh = ms.height as f64;
        if !cfg!(target_os = "windows") {
            y = my + 28.0 * scale;
        }
        let min_x = mx + margin;
        let max_x = (mx + mw - w - margin).max(min_x);
        let min_y = my + margin;
        let max_y = (my + mh - h - margin).max(min_y);
        x = x.clamp(min_x, max_x);
        y = y.clamp(min_y, max_y);
    }
    let _ = win.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
    let _ = win.show();
    let _ = win.set_focus();
}

fn main() {
    // 开发/自检用：--probe 直接打印探测结果的 JSON（不启动 GUI）
    if std::env::args().any(|a| a == "--probe") {
        let p = ddc::probe();
        println!(
            "{}",
            serde_json::to_string_pretty(&p).unwrap_or_else(|_| "{}".into())
        );
        return;
    }

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            platform,
            probe,
            set_value,
            hide_panel,
            resize_panel,
            list_presets,
            save_preset,
            apply_preset,
            delete_preset
        ])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // 打包的 m1ddc 位于资源目录 bin/m1ddc，优先于系统安装版本
            if let Ok(dir) = app.path().resource_dir() {
                ddc::set_resource_dir(dir);
            }

            let quit = MenuItem::with_id(
                app,
                "quit",
                "退出 Hisense Monitor Control",
                true,
                None::<&str>,
            )?;
            let menu = Menu::with_items(app, &[&quit])?;

            let tray_icon = tauri::image::Image::new_owned(TRAY_RGBA.to_vec(), 32, 32);

            let tray = TrayIconBuilder::with_id("tray");
            #[cfg(target_os = "macos")]
            let tray = tray.icon_templated(tray_icon);
            #[cfg(not(target_os = "macos"))]
            let tray = tray.icon(tray_icon);

            tray.tooltip("Hisense Monitor Control")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    if event.id() == "quit" {
                        app.exit(0);
                    }
                })
                .on_tray_icon_event(|tray, event| match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Down,
                        ..
                    } => {
                        PANEL_GENERATION.fetch_add(1, Ordering::SeqCst);
                        TRAY_MOUSE_DOWN.store(true, Ordering::SeqCst);
                    }
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        position,
                        ..
                    } => {
                        TRAY_MOUSE_DOWN.store(false, Ordering::SeqCst);
                        toggle_panel(tray.app_handle(), position);
                    }
                    TrayIconEvent::Leave { .. }
                        if TRAY_MOUSE_DOWN.swap(false, Ordering::SeqCst) =>
                    {
                        if let Some(win) = tray.app_handle().get_webview_window("main") {
                            hide_panel_if_unfocused(win);
                        }
                    }
                    _ => {}
                })
                .build(app)?;

            if let Some(win) = app.get_webview_window("main") {
                let w = win.clone();
                win.on_window_event(move |event| match event {
                    tauri::WindowEvent::Focused(true) => {
                        PANEL_GENERATION.fetch_add(1, Ordering::SeqCst);
                    }
                    tauri::WindowEvent::Focused(false) => hide_panel_if_unfocused(w.clone()),
                    _ => {}
                });
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
