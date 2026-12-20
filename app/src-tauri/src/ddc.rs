use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ControlOut {
    pub value: i64,
    pub max: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct DisplayStatus {
    pub system_source: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub refresh_hz: Option<f64>,
    pub monitor_refresh_hz: Option<f64>,
    pub hdr_enabled: Option<bool>,
    pub freesync_enabled: Option<bool>,
}

#[cfg(target_os = "windows")]
#[path = "windows_status.rs"]
mod windows_status;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ProbeOut {
    pub ok: bool,
    pub display: String,
    pub error: String,
    pub input_label: String,
    pub controls: BTreeMap<String, ControlOut>,
    pub status: DisplayStatus,
}

impl ProbeOut {
    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            display: String::new(),
            error: msg.into(),
            input_label: String::new(),
            controls: BTreeMap::new(),
            status: DisplayStatus::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SetOut {
    pub ok: bool,
    pub value: i64,
    pub error: String,
}

impl SetOut {
    pub fn fail(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            value: 0,
            error: msg.into(),
        }
    }
}

/// 已确认可由这台 27G7S-PRO 控制的项目（id, 上限）。
/// 上限来自实测：亮度/RGB 增益 100，音量按 0–100 显示
/// （固件 max 报 65535），mute 0=静音 1=有声（实测为 0/1，非 MCCS 的 1/2），
/// input 实测 8=USB-C、7=DP、5=HDMI 1、6=HDMI 2，
/// color_temp=0x14（固件 max 12，仅接受 5/8/11/12）。
/// 电源模式 (0xD6) 已移除：关屏可由系统完成，软件也唤不醒已休眠的显示器，风险大于价值。
/// 对比度 (0x12) 可读但写入被固件忽略（OSD 改 60 后回读 60，DDC 写 40–100 均不变），不纳入。
/// 黑电平 RGB（0x6C/6E/70）虽实测可写，但对应 OSD 选项不明、属工厂校准级参数，未纳入界面。
pub const SPECS: [(&str, i64); 8] = [
    ("luminance", 100),
    ("red", 100),
    ("green", 100),
    ("blue", 100),
    ("volume", 100),
    ("mute", 1),
    ("input", 14),
    ("color_temp", 12),
];

pub fn spec_max(id: &str) -> Option<i64> {
    SPECS.iter().find(|(s, _)| *s == id).map(|(_, m)| *m)
}

/// 应用资源目录（由 main.rs 启动时设置）；打包的 m1ddc 位于 `<resource_dir>/bin/m1ddc`。
static RESOURCE_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn set_resource_dir(dir: PathBuf) {
    let _ = RESOURCE_DIR.set(dir);
}

/// DDC 通道同一时刻只允许一个请求（拖动多条滑杆 / 预设 / 刷新并发时会互相干扰）。
static DDC_LOCK: Mutex<()> = Mutex::new(());

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use std::path::Path;

    /// 探测时选中的显示器（系统 UUID, EDID 名称）。写入时按 UUID 重新定位同一台，
    /// 回退按名称；找不到就报错，绝不退回到其它显示器。
    static TARGET: Mutex<Option<(Option<String>, String)>> = Mutex::new(None);

    #[derive(Clone, Debug)]
    struct Display {
        index: u32,
        name: String,
        uuid: Option<String>,
    }

    const SYSTEM_PATHS: [&str; 3] = [
        "/opt/homebrew/bin/m1ddc",
        "/usr/local/bin/m1ddc",
        "/usr/bin/m1ddc",
    ];

    fn bundled_bin(name: &str) -> Option<String> {
        if let Some(dir) = super::RESOURCE_DIR.get() {
            let p = dir.join("bin").join(name);
            if p.is_file() {
                return Some(p.to_string_lossy().into_owned());
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(p) = exe
                .parent()
                .and_then(|macos| macos.parent())
                .map(|contents| contents.join("Resources").join("bin").join(name))
            {
                if p.is_file() {
                    return Some(p.to_string_lossy().into_owned());
                }
            }
        }
        let dev = Path::new(env!("CARGO_MANIFEST_DIR")).join("bin").join(name);
        if dev.is_file() {
            return Some(dev.to_string_lossy().into_owned());
        }
        None
    }

    fn bin() -> Option<String> {
        if let Ok(p) = std::env::var("HISENSE_M1DDC") {
            if Path::new(&p).is_file() {
                return Some(p);
            }
        }
        if let Some(p) = bundled_bin("m1ddc") {
            return Some(p);
        }
        for p in SYSTEM_PATHS {
            if Path::new(p).is_file() {
                return Some(p.to_string());
            }
        }
        None
    }

    fn run(bin: &str, args: &[String]) -> (i32, String, String) {
        match std::process::Command::new(bin).args(args).output() {
            Ok(o) => (
                o.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&o.stdout).trim().to_string(),
                String::from_utf8_lossy(&o.stderr).trim().to_string(),
            ),
            Err(e) => (-1, String::new(), e.to_string()),
        }
    }

    fn parse_int(s: &str) -> Option<i64> {
        let t = s.trim();
        if let Ok(v) = t.parse::<i64>() {
            return Some(v);
        }
        for line in t.lines() {
            if let Ok(v) = line.trim().parse::<i64>() {
                return Some(v);
            }
        }
        None
    }

    /// 解析 `m1ddc display list` 的一行，形如 `[1] 27G7S-PRO (UUID…)`。
    fn parse_display_line(raw: &str) -> Option<Display> {
        let s = raw.trim();
        if !s.starts_with('[') {
            return None;
        }
        let end = s.find(']')?;
        let idx: u32 = s[1..end].trim().parse().ok()?;
        let rest = s[end + 1..].trim();
        let name = rest.split(" (").next().unwrap_or(rest).trim();
        let name = if name.is_empty() || name.starts_with("(EDID") || name.contains("not readable")
        {
            format!("显示器 {}", idx)
        } else {
            name.to_string()
        };
        let uuid = rest
            .rsplit_once(" (")
            .and_then(|(_, tail)| tail.strip_suffix(')'))
            .filter(|s| {
                s.len() == 36
                    && s.chars().enumerate().all(|(i, c)| {
                        if [8, 13, 18, 23].contains(&i) {
                            c == '-'
                        } else {
                            c.is_ascii_hexdigit()
                        }
                    })
            })
            .map(str::to_string);
        Some(Display {
            index: idx,
            name,
            uuid,
        })
    }

    fn list_displays(bin: &str) -> Vec<Display> {
        let (code, out, _err) = run(bin, &["display".into(), "list".into()]);
        if code != 0 {
            return Vec::new();
        }
        out.lines().filter_map(parse_display_line).collect()
    }

    /// 该路 DDC 是否有应答（同型号经 USB-C 与 HDMI 同时接入时，两条链路 EDID 同名，
    /// 只有当前活动输入那一路会应答 DDC）。
    fn responds(bin: &str, index: u32) -> bool {
        get_control(bin, index, "luminance").is_some() || get_control(bin, index, "input").is_some()
    }

    /// 优先沿用上次目标（UUID 优先，其次同名）；在候选里选能应答 DDC 的那一路，
    /// 全部无应答时保持旧行为：取第一台 EDID 名称可读的，再退到第一台。
    fn select_display(bin: &str, disps: &[Display]) -> Option<Display> {
        let stored = TARGET.lock().map(|g| g.clone()).unwrap_or(None);
        let mut order: Vec<usize> = Vec::new();
        if let Some((ref uuid, ref name)) = stored {
            if let Some(u) = uuid.as_deref() {
                if let Some(i) = disps.iter().position(|d| d.uuid.as_deref() == Some(u)) {
                    order.push(i);
                }
            }
            for (i, d) in disps.iter().enumerate() {
                if &d.name == name && !order.contains(&i) {
                    order.push(i);
                }
            }
        }
        for i in 0..disps.len() {
            if !order.contains(&i) {
                order.push(i);
            }
        }
        if let Some(&i) = order.iter().find(|&&i| responds(bin, disps[i].index)) {
            return Some(disps[i].clone());
        }
        order
            .iter()
            .map(|&i| &disps[i])
            .find(|d| !d.name.starts_with("显示器 "))
            .or_else(|| order.first().map(|&i| &disps[i]))
            .cloned()
    }

    fn display_status(display: &Display) -> DisplayStatus {
        let Some(uuid) = &display.uuid else {
            return DisplayStatus::default();
        };
        let Some(helper) = bundled_bin("display-info") else {
            return DisplayStatus::default();
        };
        let (code, out, _) = run(&helper, std::slice::from_ref(uuid));
        if code != 0 {
            return DisplayStatus::default();
        }
        let mut status: DisplayStatus = serde_json::from_str(&out).unwrap_or_default();
        status.system_source = "macOS".into();
        status
    }

    /// 控件 id → m1ddc 命令参数：命名控件直接用名字，新增项走打补丁的 0xNN 十六进制码。
    fn ddc_arg(id: &str) -> String {
        match id {
            "color_temp" => "0x14".to_string(),
            other => other.to_string(),
        }
    }

    fn get_control(bin: &str, display: u32, id: &str) -> Option<i64> {
        let args = vec![
            "display".to_string(),
            display.to_string(),
            "get".to_string(),
            ddc_arg(id),
        ];
        // 唤醒瞬间链路会短暂丢应答（实测唤醒 1–2 秒内约 1/5 次 “no valid reply”）：
        // 明确“不支持”才立即放弃，其余最多再试 2 次；正常状态下一次即成功。
        for attempt in 0..3 {
            let (code, out, err) = run(bin, &args);
            if code == 0 {
                if let Some(v) = parse_int(&out) {
                    return Some(v);
                }
            } else {
                let msg = format!("{} {}", out, err).to_lowercase();
                if msg.contains("support") {
                    return None;
                }
            }
            if attempt < 2 {
                std::thread::sleep(std::time::Duration::from_millis(if attempt == 0 {
                    120
                } else {
                    350
                }));
            }
        }
        None
    }

    pub fn probe() -> ProbeOut {
        let Some(bin) = bin() else {
            return ProbeOut::err(
                "未找到 m1ddc（应随应用一起打包；开发环境可 brew install m1ddc）",
            );
        };
        let disps = list_displays(&bin);
        let Some(display) = select_display(&bin, &disps) else {
            return ProbeOut::err("未发现外接显示器：请确认显示器已开机，并处于本机连接的输入口");
        };
        let idx = display.index;
        let name = display.name.clone();
        if let Ok(mut g) = TARGET.lock() {
            *g = Some((display.uuid.clone(), name.clone()));
        }

        let mut controls = BTreeMap::new();
        for (id, defmax) in SPECS {
            let Some(v) = get_control(&bin, idx, id) else {
                continue;
            };
            let max = defmax.max(1);
            let value = v.clamp(0, max);
            controls.insert(id.to_string(), ControlOut { value, max });
        }
        if controls.is_empty() {
            return ProbeOut::err("未读到任何可控项：请确认显示器已开启 DDC/CI");
        }
        let input_label = match controls.get("input").map(|c| c.value) {
            Some(5) => "HDMI 1".to_string(),
            Some(6) => "HDMI 2".to_string(),
            Some(7) => "DP".to_string(),
            Some(8) => "USB-C".to_string(),
            Some(v) => format!("输入码 {}", v),
            None => String::new(),
        };
        let mut status = display_status(&display);
        status.monitor_refresh_hz = get_control(&bin, idx, "0xAE")
            .filter(|v| *v > 0 && *v < 65535)
            .map(|v| v as f64 / 100.0);
        ProbeOut {
            ok: true,
            display: name,
            error: String::new(),
            input_label,
            controls,
            status,
        }
    }

    pub fn set(id: &str, value: i64) -> SetOut {
        let Some(max) = spec_max(id) else {
            return SetOut::fail(format!("不支持的控件：{}", id));
        };
        let Some(bin) = bin() else {
            return SetOut::fail("未找到 m1ddc");
        };
        let stored = TARGET.lock().map(|g| g.clone()).unwrap_or(None);
        let Some((stored_uuid, target_name)) = stored else {
            return SetOut::fail("尚未探测到目标显示器，请先刷新");
        };
        // 每次调用都重新列举，按 UUID 定位到同一台显示器（序号可能随枚举变化）；
        // 同名多路时选有应答的那一路。
        let disps = list_displays(&bin);
        let by_uuid = stored_uuid
            .as_deref()
            .and_then(|u| disps.iter().find(|d| d.uuid.as_deref() == Some(u)));
        let display = match by_uuid {
            Some(d) => d,
            None => {
                let same: Vec<&Display> = disps.iter().filter(|d| d.name == target_name).collect();
                if same.is_empty() {
                    return SetOut::fail(format!(
                        "目标显示器「{}」未连接，已取消写入",
                        target_name
                    ));
                }
                match same.iter().position(|d| responds(&bin, d.index)) {
                    Some(i) => same[i],
                    None => same[0],
                }
            }
        };
        let idx = display.index;
        let val = value.clamp(0, max);
        let args = vec![
            "display".to_string(),
            idx.to_string(),
            "set".to_string(),
            ddc_arg(id),
            val.to_string(),
        ];
        let (code, out, err) = run(&bin, &args);
        if code != 0 {
            let msg = if !err.is_empty() {
                err
            } else if !out.is_empty() {
                out
            } else {
                "写入失败".to_string()
            };
            return SetOut::fail(msg);
        }
        // 输入源写入会让当前这条 DDC 链路随输入一起失联：读回没有意义，
        // 若过渡期读到旧值还会触发补写，可能让显示器重新开始切换，故直接返回。
        if id == "input" {
            return SetOut {
                ok: true,
                value: val,
                error: String::new(),
            };
        }
        // 写后读回校验：这台固件偶发第一次 set 返回成功但未生效（尤其 0x14），
        // 读回不一致时补写一次再返回最终读回值。
        let mut rb = get_control(&bin, idx, id).unwrap_or(val);
        if rb != val {
            std::thread::sleep(std::time::Duration::from_millis(150));
            let _ = run(&bin, &args);
            rb = get_control(&bin, idx, id).unwrap_or(rb);
        }
        SetOut {
            ok: true,
            value: rb,
            error: String::new(),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn status_identity_uses_only_a_valid_uuid_from_the_selected_display() {
            let display =
                parse_display_line("[2] 27G7S-PRO (12345678-1234-ABCD-9876-1234567890AB)").unwrap();
            assert_eq!(display.index, 2);
            assert_eq!(display.name, "27G7S-PRO");
            assert_eq!(
                display.uuid.as_deref(),
                Some("12345678-1234-ABCD-9876-1234567890AB")
            );
            for line in ["[1] 27G7S-PRO", "[1] 27G7S-PRO (unavailable)"] {
                assert!(parse_display_line(line).unwrap().uuid.is_none());
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;

    const VCP: [(&str, u8); 8] = [
        ("luminance", 0x10),
        ("red", 0x16),
        ("green", 0x18),
        ("blue", 0x1A),
        ("volume", 0x62),
        ("mute", 0x8D),
        ("input", 0x60),
        ("color_temp", 0x14),
    ];

    /// 探测时选中的物理显示器（描述, 枚举序号）。写入只针对同一台。
    static TARGET: Mutex<Option<(String, usize)>> = Mutex::new(None);

    type Hmonitor = isize;
    type Hdc = isize;
    type Lparam = isize;

    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct PhysicalMonitor {
        h: isize,
        desc: [u16; 128],
    }

    struct Monitor {
        physical: PhysicalMonitor,
        logical: Option<Hmonitor>,
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumDisplayMonitors(
            hdc: Hdc,
            clip: *const Rect,
            callback: extern "system" fn(Hmonitor, Hdc, *mut Rect, Lparam) -> i32,
            data: Lparam,
        ) -> i32;
    }

    #[link(name = "dxva2")]
    extern "system" {
        fn GetNumberOfPhysicalMonitorsFromHMONITOR(hmon: Hmonitor, count: *mut u32) -> i32;
        fn GetPhysicalMonitorsFromHMONITOR(
            hmon: Hmonitor,
            count: u32,
            arr: *mut PhysicalMonitor,
        ) -> i32;
        fn GetVCPFeatureAndVCPFeatureReply(
            hmon: isize,
            code: u8,
            vct: *mut i32,
            cur: *mut u32,
            max: *mut u32,
        ) -> i32;
        fn SetVCPFeature(hmon: isize, code: u8, value: u32) -> i32;
        fn DestroyPhysicalMonitor(hmon: isize) -> i32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            hkey: usize,
            subkey: *const u16,
            options: u32,
            sam: u32,
            result: *mut usize,
        ) -> i32;
        fn RegQueryValueExW(
            hkey: usize,
            name: *const u16,
            reserved: *mut u32,
            kind: *mut u32,
            data: *mut u8,
            size: *mut u32,
        ) -> i32;
        fn RegEnumKeyExW(
            hkey: usize,
            index: u32,
            name: *mut u16,
            name_len: *mut u32,
            reserved: *mut u32,
            class: *mut u16,
            class_len: *mut u32,
            last_write: *mut u64,
        ) -> i32;
        fn RegCloseKey(hkey: usize) -> i32;
    }

    const HKEY_LOCAL_MACHINE: usize = 0x8000_0002u32 as i32 as isize as usize;
    const KEY_READ: u32 = 0x20019;
    const REG_BINARY: u32 = 3;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn from_wide(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    /// 解析 EDID 的 0xFC 显示器名称描述符（如 27G7S-PRO）。
    fn parse_edid_name(edid: &[u8]) -> Option<String> {
        let end = edid.len().min(128);
        let mut off = 54;
        while off + 18 <= end {
            let block = &edid[off..off + 18];
            if block[3] == 0xFC {
                let raw = &block[5..18];
                let cut = raw
                    .iter()
                    .position(|&b| b == 0 || b == 0x0A || b == 0x0D)
                    .unwrap_or(raw.len());
                let text: String = raw[..cut]
                    .iter()
                    .map(|&b| b as char)
                    .filter(|c| c.is_ascii_graphic() || *c == ' ')
                    .collect();
                let t = text.trim();
                if !t.is_empty() {
                    return Some(t.to_string());
                }
            }
            off += 18;
        }
        None
    }

    /// 从注册表 Enum\DISPLAY\<HEC1143>\*\Device Parameters\EDID 读取该型号的 EDID。
    fn read_edid_name(model_id: &str) -> Option<String> {
        let base = wide(&format!(
            "SYSTEM\\CurrentControlSet\\Enum\\DISPLAY\\{model_id}"
        ));
        let mut root: usize = 0;
        if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, base.as_ptr(), 0, KEY_READ, &mut root) } != 0
        {
            return None;
        }
        let mut found = None;
        let mut index = 0u32;
        loop {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            let rc = unsafe {
                RegEnumKeyExW(
                    root,
                    index,
                    name.as_mut_ptr(),
                    &mut len,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if rc != 0 {
                break;
            }
            index += 1;
            let instance = String::from_utf16_lossy(&name[..len as usize]);
            let path = wide(&format!(
                "SYSTEM\\CurrentControlSet\\Enum\\DISPLAY\\{model_id}\\{instance}\\Device Parameters"
            ));
            let mut key: usize = 0;
            if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, path.as_ptr(), 0, KEY_READ, &mut key) }
                == 0
            {
                let value = wide("EDID");
                let mut kind = 0u32;
                let mut size = 0u32;
                let rc = unsafe {
                    RegQueryValueExW(
                        key,
                        value.as_ptr(),
                        std::ptr::null_mut(),
                        &mut kind,
                        std::ptr::null_mut(),
                        &mut size,
                    )
                };
                if rc == 0 && kind == REG_BINARY && size > 0 && size <= 4096 {
                    let mut buf = vec![0u8; size as usize];
                    let rc = unsafe {
                        RegQueryValueExW(
                            key,
                            value.as_ptr(),
                            std::ptr::null_mut(),
                            &mut kind,
                            buf.as_mut_ptr(),
                            &mut size,
                        )
                    };
                    if rc == 0 {
                        found = parse_edid_name(&buf[..size as usize]);
                    }
                }
                unsafe { RegCloseKey(key) };
            }
            if found.is_some() {
                break;
            }
        }
        unsafe { RegCloseKey(root) };
        found
    }

    /// 逻辑显示器对应的 EDID 型号名。Windows 的物理显示器描述只是通用驱动名
    /// （"Generic PnP Monitor"），真实型号要从 EDID 取。
    fn edid_monitor_name(hmon: Hmonitor) -> Option<String> {
        use windows::core::PCWSTR;
        use windows::Win32::Graphics::Gdi::{
            EnumDisplayDevicesW, GetMonitorInfoW, DISPLAY_DEVICEW, HMONITOR, MONITORINFO,
            MONITORINFOEXW,
        };
        let mut info = MONITORINFOEXW {
            monitorInfo: MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFOEXW>() as u32,
                ..Default::default()
            },
            ..Default::default()
        };
        if !unsafe {
            GetMonitorInfoW(
                HMONITOR(hmon as *mut core::ffi::c_void),
                &mut info.monitorInfo,
            )
        }
        .as_bool()
        {
            return None;
        }
        let mut device = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        if !unsafe { EnumDisplayDevicesW(PCWSTR(info.szDevice.as_ptr()), 0, &mut device, 0) }
            .as_bool()
        {
            return None;
        }
        let id = from_wide(&device.DeviceID);
        // 形如 MONITOR\HEC1143\{4d36e96e-...}\0005，取 HEC1143 去 Enum\DISPLAY 下找 EDID。
        let model = id
            .strip_prefix("MONITOR\\")
            .or_else(|| id.strip_prefix("DISPLAY\\"))?
            .split('\\')
            .next()?;
        if model.is_empty() {
            return None;
        }
        read_edid_name(model)
    }

    extern "system" fn enum_cb(hmon: Hmonitor, _hdc: Hdc, _rc: *mut Rect, data: Lparam) -> i32 {
        unsafe {
            let v = &mut *(data as *mut Vec<Hmonitor>);
            v.push(hmon);
        }
        1
    }

    fn monitors() -> Vec<Monitor> {
        let mut hmons: Vec<Hmonitor> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                0,
                std::ptr::null(),
                enum_cb,
                &mut hmons as *mut Vec<Hmonitor> as Lparam,
            );
        }
        let mut out: Vec<Monitor> = Vec::new();
        for hm in hmons {
            unsafe {
                let mut n: u32 = 0;
                if GetNumberOfPhysicalMonitorsFromHMONITOR(hm, &mut n) == 0 || n == 0 {
                    continue;
                }
                let mut arr: Vec<PhysicalMonitor> = (0..n)
                    .map(|_| PhysicalMonitor {
                        h: 0,
                        desc: [0; 128],
                    })
                    .collect();
                if GetPhysicalMonitorsFromHMONITOR(hm, n, arr.as_mut_ptr()) != 0 {
                    out.extend(arr.into_iter().map(|physical| Monitor {
                        physical,
                        logical: (n == 1).then_some(hm),
                    }));
                }
            }
        }
        out
    }

    fn desc_of(m: &PhysicalMonitor) -> String {
        let end = m.desc.iter().position(|&c| c == 0).unwrap_or(m.desc.len());
        let s = String::from_utf16_lossy(&m.desc[..end]);
        let t = s.trim();
        if t.is_empty() {
            "外接显示器".to_string()
        } else {
            t.to_string()
        }
    }

    fn get_vcp(h: isize, code: u8) -> Option<(i64, i64)> {
        let (mut vct, mut cur, mut max) = (0i32, 0u32, 0u32);
        let ok = unsafe { GetVCPFeatureAndVCPFeatureReply(h, code, &mut vct, &mut cur, &mut max) };
        if ok == 0 {
            None
        } else {
            Some((cur as i64, max as i64))
        }
    }

    fn destroy_all(mons: &[Monitor]) {
        for m in mons {
            unsafe {
                DestroyPhysicalMonitor(m.physical.h);
            }
        }
    }

    pub fn probe() -> ProbeOut {
        let mons = monitors();
        if mons.is_empty() {
            return ProbeOut::err("未发现显示器：请确认显示器已开机，并以 HDMI / DP 直连显卡");
        }
        let mut found = None;
        for (i, m) in mons.iter().enumerate() {
            if get_vcp(m.physical.h, 0x10).is_none() {
                continue;
            }
            let mut controls = BTreeMap::new();
            for (id, code) in VCP {
                let Some((cur, _firmware_max)) = get_vcp(m.physical.h, code) else {
                    continue;
                };
                let max = spec_max(id).unwrap_or(100).max(1);
                controls.insert(
                    id.to_string(),
                    ControlOut {
                        value: cur.clamp(0, max),
                        max,
                    },
                );
            }
            if !controls.is_empty() {
                let mut status = m
                    .logical
                    .map(super::windows_status::read)
                    .unwrap_or_else(|| DisplayStatus {
                        system_source: "Windows".into(),
                        ..Default::default()
                    });
                status.monitor_refresh_hz = get_vcp(m.physical.h, 0xAE)
                    .map(|(value, _)| value)
                    .filter(|value| *value > 0 && *value < 65535)
                    .map(|value| value as f64 / 100.0);
                found = Some((
                    i,
                    desc_of(&m.physical),
                    m.logical.and_then(edid_monitor_name),
                    controls,
                    status,
                ));
                break;
            }
        }
        destroy_all(&mons);
        match found {
            Some((ord, name, edid_name, controls, status)) => {
                if let Ok(mut g) = TARGET.lock() {
                    *g = Some((name.clone(), ord));
                }
                let input_label = match controls.get("input").map(|c| c.value) {
                    Some(5) => "HDMI 1".to_string(),
                    Some(6) => "HDMI 2".to_string(),
                    Some(7) => "DP".to_string(),
                    Some(8) => "USB-C".to_string(),
                    Some(v) => format!("输入码 {}", v),
                    None => String::new(),
                };
                ProbeOut {
                    ok: true,
                    display: edid_name.unwrap_or(name),
                    error: String::new(),
                    input_label,
                    controls,
                    status,
                }
            }
            None => ProbeOut::err("未读到任何可控项：请确认显示器已开启 DDC/CI"),
        }
    }

    pub fn set(id: &str, value: i64) -> SetOut {
        let Some(spec_max) = spec_max(id) else {
            return SetOut::fail(format!("不支持的控件：{}", id));
        };
        let Some(code) = VCP.iter().find(|(i, _)| *i == id).map(|(_, c)| *c) else {
            return SetOut::fail(format!("不支持的控件：{}", id));
        };
        let stored = TARGET.lock().map(|g| g.clone()).unwrap_or(None);
        let Some((target_name, ord)) = stored else {
            return SetOut::fail("尚未探测到目标显示器，请先刷新");
        };
        let val = value.clamp(0, spec_max) as u32;
        let mons = monitors();
        // 按探测时的描述定位同一台；同名多台时优先用原枚举序号
        let matches: Vec<usize> = mons
            .iter()
            .enumerate()
            .filter(|(_, m)| desc_of(&m.physical) == target_name)
            .map(|(i, _)| i)
            .collect();
        let pick = if matches.contains(&ord) {
            Some(ord)
        } else {
            matches.first().cloned()
        };
        let Some(i) = pick else {
            destroy_all(&mons);
            return SetOut::fail(format!("目标显示器「{}」未连接，已取消写入", target_name));
        };
        let ok = unsafe { SetVCPFeature(mons[i].physical.h, code, val) };
        // 与 macOS 相同：切换输入源后本链路会失联，读回/补写既无意义又可能重触发切换。
        if ok != 0 && code == 0x60 {
            destroy_all(&mons);
            return SetOut {
                ok: true,
                value: val as i64,
                error: String::new(),
            };
        }
        let mut rb = get_vcp(mons[i].physical.h, code)
            .map(|(cur, _)| cur)
            .unwrap_or(val as i64);
        if ok != 0 && rb != val as i64 {
            // 与 macOS 相同：写后读回不一致时补写一次
            unsafe { SetVCPFeature(mons[i].physical.h, code, val) };
            rb = get_vcp(mons[i].physical.h, code)
                .map(|(cur, _)| cur)
                .unwrap_or(rb);
        }
        destroy_all(&mons);
        if ok != 0 {
            SetOut {
                ok: true,
                value: rb,
                error: String::new(),
            }
        } else {
            SetOut::fail(format!("写入目标显示器「{}」失败", target_name))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn edid_with_descriptor(kind: u8, text: &[u8]) -> Vec<u8> {
            let mut edid = vec![0u8; 128];
            edid[54..57].copy_from_slice(&[0, 0, 0]);
            edid[57] = kind;
            edid[58] = 0;
            let n = text.len().min(13);
            edid[59..59 + n].copy_from_slice(&text[..n]);
            if n < 13 {
                edid[59 + n] = 0x0A;
            }
            edid
        }

        #[test]
        fn parses_edid_monitor_name_descriptor() {
            let edid = edid_with_descriptor(0xFC, b"27G7S-PRO\n");
            assert_eq!(parse_edid_name(&edid).as_deref(), Some("27G7S-PRO"));
        }

        #[test]
        fn ignores_other_edid_descriptors_and_blank_names() {
            assert_eq!(
                parse_edid_name(&edid_with_descriptor(0xFF, b"SN12345\n")),
                None
            );
            assert_eq!(parse_edid_name(&edid_with_descriptor(0xFC, b"   ")), None);
            assert_eq!(parse_edid_name(&[]), None);
        }

        #[test]
        fn rejects_short_or_truncated_edid() {
            let mut edid = edid_with_descriptor(0xFC, b"27G7S-PRO");
            edid.truncate(60);
            assert_eq!(parse_edid_name(&edid), None);
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    use super::*;

    pub fn probe() -> ProbeOut {
        ProbeOut::err("当前平台尚未支持")
    }

    pub fn set(_id: &str, _value: i64) -> SetOut {
        SetOut::fail("当前平台尚未支持")
    }
}

/// 所有 DDC 读写的统一入口：串行执行，避免 m1ddc 并发进程 / I2C 通道互相干扰。
pub fn probe() -> ProbeOut {
    let _g = DDC_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    imp::probe()
}

pub fn set(id: &str, value: i64) -> SetOut {
    let _g = DDC_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    imp::set(id, value)
}
