#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
#[cfg(target_os = "windows")]
use std::sync::Mutex;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewWindow,
};
#[cfg(not(target_os = "macos"))]
use tauri_plugin_autostart::ManagerExt as AutostartManagerExt;

mod ddc;
#[cfg(target_os = "macos")]
mod macos_autostart;
mod updater;
#[cfg(target_os = "windows")]
mod windows_frame;

/// 托盘图标：32x32 黑色 alpha 模板图（RGBA，由 scripts/make-icons.swift 生成）
#[cfg(target_os = "macos")]
const TRAY_RGBA: &[u8] = include_bytes!("../icons/tray.rgba");
#[cfg(not(target_os = "macos"))]
const TRAY_RGBA: &[u8] = include_bytes!("../icons/tray-win.rgba");

static PANEL_GENERATION: AtomicU64 = AtomicU64::new(0);
static TRAY_MOUSE_DOWN: AtomicBool = AtomicBool::new(false);

#[cfg(any(target_os = "windows", test))]
#[derive(Default)]
struct PanelOpening {
    generation: u64,
    active: bool,
}

#[cfg(any(target_os = "windows", test))]
impl PanelOpening {
    fn begin(&mut self) -> u64 {
        self.generation += 1;
        self.active = true;
        self.generation
    }

    fn cancel(&mut self) {
        self.generation += 1;
        self.active = false;
    }

    fn is_current(&self, generation: u64) -> bool {
        self.active && self.generation == generation
    }

    fn finish(&mut self, generation: u64) -> bool {
        if !self.is_current(generation) {
            return false;
        }
        self.active = false;
        true
    }
}

#[cfg(target_os = "windows")]
static WINDOWS_OPENING: Mutex<PanelOpening> = Mutex::new(PanelOpening {
    generation: 0,
    active: false,
});

#[tauri::command]
fn platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
fn autostart_status(app: AppHandle) -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    let manager = app.state::<macos_autostart::MacAutostart>();
    #[cfg(not(target_os = "macos"))]
    let manager = app.autolaunch();
    manager.is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    let manager = app.state::<macos_autostart::MacAutostart>();
    #[cfg(not(target_os = "macos"))]
    let manager = app.autolaunch();
    if enabled {
        manager.enable()
    } else {
        manager.disable()
    }
    .map_err(|e| e.to_string())?;
    let actual = manager.is_enabled().map_err(|e| e.to_string())?;
    if actual != enabled {
        return Err("系统未保存开机自启设置".into());
    }
    Ok(actual)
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
    #[cfg(target_os = "windows")]
    WINDOWS_OPENING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .cancel();
    let _ = window.hide();
}

#[cfg(target_os = "windows")]
fn left_mouse_down() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(vkey: i32) -> i16;
    }
    const VK_LBUTTON: i32 = 0x01;
    unsafe { (GetAsyncKeyState(VK_LBUTTON) as u16 & 0x8000) != 0 }
}

fn hide_panel_if_unfocused(window: WebviewWindow) {
    #[cfg(target_os = "windows")]
    if WINDOWS_OPENING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .active
    {
        return;
    }
    let generation = PANEL_GENERATION.load(Ordering::SeqCst);
    // 失焦可能先于同一次托盘点击到达，等点击处理完后再确认是否仍需隐藏。
    tauri::async_runtime::spawn_blocking(move || {
        std::thread::sleep(std::time::Duration::from_millis(75));
        // Windows 的托盘点击事件要等鼠标松开才派发：按住期间不要抢先隐藏，
        // 否则松开后的切换会看到面板“已隐藏”而重新打开，表现为闪烁且关不掉。
        #[cfg(target_os = "windows")]
        {
            let mut held = false;
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(2000);
            while left_mouse_down() && std::time::Instant::now() < deadline {
                held = true;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            if held {
                // 松开后给这次点击的托盘 Up 事件留出处理时间，由它来开关面板。
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
        }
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

fn show_panel(window: WebviewWindow) {
    #[cfg(target_os = "windows")]
    let generation = WINDOWS_OPENING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .begin();
    let _ = window.show();
    let _ = window.set_focus();
    #[cfg(target_os = "windows")]
    tauri::async_runtime::spawn_blocking(move || {
        std::thread::sleep(std::time::Duration::from_millis(150));
        let app = window.app_handle().clone();
        let focus_window = window.clone();
        let _ = app.run_on_main_thread(move || {
            let current = WINDOWS_OPENING
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_current(generation);
            if current
                && focus_window.is_visible().unwrap_or(false)
                && !focus_window.is_focused().unwrap_or(true)
                && windows_frame::foreground_is_tray()
            {
                let _ = focus_window.set_focus();
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(75));
        let _ = app.run_on_main_thread(move || {
            let current = WINDOWS_OPENING
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .finish(generation);
            if current {
                hide_panel_if_unfocused(window);
            }
        });
    });
}

#[tauri::command]
fn resize_panel(window: WebviewWindow, height: f64) -> f64 {
    #[cfg(target_os = "windows")]
    if let (Ok(Some(monitor)), Ok(position), Ok(size)) = (
        window.current_monitor(),
        window.outer_position(),
        window.inner_size(),
    ) {
        let (new_size, new_position, limit) = fit_windows_panel(
            *monitor.work_area(),
            monitor.scale_factor(),
            height,
            position.x as f64,
            position.y as f64 + size.height as f64,
        );
        let visible = window.is_visible().unwrap_or(false);
        let _ = window.set_size(new_size);
        if visible {
            let _ = window.set_position(new_position);
        }
        return limit;
    }
    let h = height.clamp(120.0, 680.0);
    let _ = window.set_size(LogicalSize::new(360.0, h));
    680.0
}

#[cfg(any(target_os = "windows", test))]
fn fit_windows_panel(
    area: tauri::PhysicalRect<i32, u32>,
    scale: f64,
    height: f64,
    x: f64,
    bottom: f64,
) -> (LogicalSize<f64>, PhysicalPosition<i32>, f64) {
    let margin = 6.0 * scale;
    let left = area.position.x as f64 + margin;
    let top = area.position.y as f64 + margin;
    let right = area.position.x as f64 + area.size.width as f64 - margin;
    let lower = area.position.y as f64 + area.size.height as f64 - margin;
    let limit = ((lower - top).max(scale) / scale).min(680.0);
    let h = height.clamp(120.0, 680.0).min(limit);
    let width = 360.0 * scale;
    let x = x.clamp(left, (right - width).max(left));
    let y = (bottom.min(lower) - h * scale).clamp(top, (lower - h * scale).max(top));
    (
        LogicalSize::new(360.0, h),
        PhysicalPosition::new(x.round() as i32, y.round() as i32),
        limit,
    )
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
        hide_panel(win);
        return;
    }
    let size = win
        .inner_size()
        .unwrap_or(tauri::PhysicalSize::new(360, 520));
    let w = size.width as f64;
    let h = size.height as f64;

    #[cfg(target_os = "windows")]
    if let Some(monitor) = win
        .monitor_from_point(pos.x, pos.y)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten())
    {
        let scale = monitor.scale_factor();
        let (new_size, new_position, limit) = fit_windows_panel(
            *monitor.work_area(),
            scale,
            h / scale,
            pos.x - 360.0 * scale / 2.0,
            pos.y - 10.0 * scale,
        );
        let _ = win.set_size(new_size);
        let _ = win.set_position(new_position);
        let _ = win.eval(format!(
            "document.documentElement.style.setProperty('--panel-max-height', '{limit}px')"
        ));
        show_panel(win);
        return;
    }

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
    show_panel(win);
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

    let builder = tauri::Builder::default();
    #[cfg(not(target_os = "macos"))]
    let builder = builder.plugin(tauri_plugin_autostart::Builder::new().build());

    builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updater::UpdateState::default())
        .invoke_handler(tauri::generate_handler![
            platform,
            updater::app_version,
            updater::check_update,
            updater::download_update,
            updater::install_update,
            autostart_status,
            set_autostart,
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
            {
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                let manager = macos_autostart::MacAutostart::new(app.handle())?;
                if let Err(error) = manager.migrate() {
                    eprintln!("更新开机自启注册失败：{error}");
                }
                app.manage(manager);
            }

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
                #[cfg(target_os = "windows")]
                if let Ok(hwnd) = win.hwnd() {
                    if let Err(error) =
                        windows_frame::configure(windows::Win32::Foundation::HWND(hwnd.0))
                    {
                        eprintln!("Windows native rounded corners unavailable: {error}");
                    }
                }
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

#[cfg(test)]
mod panel_tests {
    use super::*;
    use tauri::{PhysicalRect, PhysicalSize};

    fn area(x: i32, y: i32, width: u32, height: u32) -> PhysicalRect<i32, u32> {
        PhysicalRect {
            position: PhysicalPosition::new(x, y),
            size: PhysicalSize::new(width, height),
        }
    }

    #[test]
    fn expansion_and_collapse_keep_the_bottom_above_the_taskbar() {
        let work = area(0, 0, 1920, 1040);
        let (_, collapsed, _) = fit_windows_panel(work, 1.0, 400.0, 1700.0, 1034.0);
        let (size, expanded, _) = fit_windows_panel(work, 1.0, 650.0, 1700.0, 1034.0);
        assert_eq!(collapsed.y, 634);
        assert_eq!(expanded.y, 384);
        assert_eq!(expanded.y as f64 + size.height, 1034.0);
        assert_eq!(expanded.x, 1554);
        let (_, again, _) = fit_windows_panel(work, 1.0, 400.0, expanded.x as f64, 1034.0);
        assert_eq!(again, collapsed);
    }

    #[test]
    fn short_high_dpi_screen_caps_height_to_the_work_area() {
        let (size, position, limit) =
            fit_windows_panel(area(0, 0, 1920, 900), 1.5, 680.0, 1800.0, 1000.0);
        assert_eq!(limit, 588.0);
        assert_eq!(size.height, 588.0);
        assert_eq!(position, PhysicalPosition::new(1371, 9));
        assert_eq!(position.y as f64 + size.height * 1.5, 891.0);
    }

    #[test]
    fn secondary_monitor_preserves_negative_origin_and_top_taskbar_inset() {
        let (size, position, _) =
            fit_windows_panel(area(-1920, 48, 1920, 1032), 1.0, 680.0, -2000.0, 600.0);
        assert_eq!(position, PhysicalPosition::new(-1914, 54));
        assert!(position.y as f64 + size.height <= 1074.0);
    }

    #[test]
    fn initial_focus_loss_is_protected_until_opening_settles() {
        let mut state = PanelOpening::default();
        let request = state.begin();
        assert!(state.active);
        assert!(state.is_current(request));
        assert!(state.finish(request));
        assert!(!state.active);
    }

    #[test]
    fn closing_cancels_a_pending_focus_request() {
        let mut state = PanelOpening::default();
        let request = state.begin();
        state.cancel();
        assert!(!state.is_current(request));
        assert!(!state.finish(request));
        assert!(!state.active);
    }

    #[test]
    fn a_stale_request_cannot_end_the_next_opening() {
        let mut state = PanelOpening::default();
        let old = state.begin();
        state.cancel();
        let new = state.begin();
        assert!(!state.finish(old));
        assert!(state.active);
        assert!(state.is_current(new));
        assert!(state.finish(new));
    }
}
