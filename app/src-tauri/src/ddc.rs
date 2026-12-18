use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ControlOut {
    pub value: i64,
    pub max: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ProbeOut {
    pub ok: bool,
    pub display: String,
    pub error: String,
    pub input_label: String,
    pub controls: BTreeMap<String, ControlOut>,
}

impl ProbeOut {
    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            display: String::new(),
            error: msg.into(),
            input_label: String::new(),
            controls: BTreeMap::new(),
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
/// 上限来自实测：亮度/对比度/RGB 100，音量按 0–100 显示（固件 max 报 65535），
/// mute 1=静音 2=取消静音，input 当前已知值 8=USB-C，standby 为 VCP 0xD6 数值。
pub const SPECS: [(&str, i64); 9] = [
    ("luminance", 100),
    ("contrast", 100),
    ("red", 100),
    ("green", 100),
    ("blue", 100),
    ("volume", 100),
    ("mute", 2),
    ("input", 14),
    ("standby", 255),
];

pub fn spec_max(id: &str) -> Option<i64> {
    SPECS.iter().find(|(s, _)| *s == id).map(|(_, m)| *m)
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;

    const CANDIDATES: [&str; 3] = [
        "/opt/homebrew/bin/m1ddc",
        "/usr/local/bin/m1ddc",
        "/usr/bin/m1ddc",
    ];

    fn bin() -> Option<String> {
        for p in CANDIDATES {
            if std::path::Path::new(p).exists() {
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

    fn sel() -> Vec<String> {
        vec!["display".to_string(), "1".to_string()]
    }

    fn get_control(bin: &str, id: &str) -> Option<i64> {
        let mut args = sel();
        args.push("get".to_string());
        args.push(id.to_string());
        let (code, out, _err) = run(bin, &args);
        if code != 0 {
            return None;
        }
        parse_int(&out)
    }

    fn parse_display(raw: &str) -> String {
        // 形如 "[1] 27G7S-PRO (F32A0E26-...)" 或 "[1] (EDID not readable: ...)"
        let after = match raw.find(']') {
            Some(i) => raw[i + 1..].trim(),
            None => raw.trim(),
        };
        let name = after.split(" (").next().unwrap_or(after).trim();
        if name.is_empty() {
            "外接显示器".to_string()
        } else {
            name.to_string()
        }
    }

    pub fn probe() -> ProbeOut {
        let Some(bin) = bin() else {
            return ProbeOut::err("未找到 m1ddc（可 brew install m1ddc）");
        };
        let (code, out, _err) = run(&bin, &["display".into(), "list".into()]);
        if code != 0 || out.is_empty() {
            return ProbeOut::err("未发现外接显示器：请确认显示器已开机，并处于 USB-C 输入");
        }
        let display = parse_display(out.lines().next().unwrap_or(""));

        let mut controls = BTreeMap::new();
        for (id, defmax) in SPECS {
            let Some(v) = get_control(&bin, id) else {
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
            Some(8) => "USB-C".to_string(),
            Some(v) => format!("输入码 {}", v),
            None => String::new(),
        };
        ProbeOut {
            ok: true,
            display,
            error: String::new(),
            input_label,
            controls,
        }
    }

    pub fn set(id: &str, value: i64) -> SetOut {
        let Some(max) = spec_max(id) else {
            return SetOut::fail(format!("不支持的控件：{}", id));
        };
        let Some(bin) = bin() else {
            return SetOut::fail("未找到 m1ddc");
        };
        let val = value.clamp(0, max);
        let mut args = sel();
        args.push("set".to_string());
        args.push(id.to_string());
        args.push(val.to_string());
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
        // 读回真实值
        let rb = get_control(&bin, id).unwrap_or(val);
        SetOut {
            ok: true,
            value: rb,
            error: String::new(),
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;

    const VCP: [(&str, u8); 9] = [
        ("luminance", 0x10),
        ("contrast", 0x12),
        ("red", 0x16),
        ("green", 0x18),
        ("blue", 0x1A),
        ("volume", 0x62),
        ("mute", 0x8D),
        ("input", 0x60),
        ("standby", 0xD6),
    ];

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

    extern "system" fn enum_cb(hmon: Hmonitor, _hdc: Hdc, _rc: *mut Rect, data: Lparam) -> i32 {
        unsafe {
            let v = &mut *(data as *mut Vec<Hmonitor>);
            v.push(hmon);
        }
        1
    }

    fn monitors() -> Vec<PhysicalMonitor> {
        let mut hmons: Vec<Hmonitor> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                0,
                std::ptr::null(),
                enum_cb,
                &mut hmons as *mut Vec<Hmonitor> as Lparam,
            );
        }
        let mut out: Vec<PhysicalMonitor> = Vec::new();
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
                    out.extend(arr);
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

    fn destroy_all(mons: &[PhysicalMonitor]) {
        for m in mons {
            unsafe {
                DestroyPhysicalMonitor(m.h);
            }
        }
    }

    pub fn probe() -> ProbeOut {
        let mons = monitors();
        if mons.is_empty() {
            return ProbeOut::err("未发现显示器：请确认显示器已开机，并以 HDMI / DP 直连显卡");
        }
        let mut found: Option<(String, BTreeMap<String, ControlOut>)> = None;
        for m in &mons {
            if get_vcp(m.h, 0x10).is_none() {
                continue;
            }
            let mut controls = BTreeMap::new();
            for (id, code) in VCP {
                let Some((cur, _firmware_max)) = get_vcp(m.h, code) else {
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
                found = Some((desc_of(m), controls));
                break;
            }
        }
        destroy_all(&mons);
        match found {
            Some((name, controls)) => {
                let input_label = match controls.get("input").map(|c| c.value) {
                    Some(8) => "USB-C".to_string(),
                    Some(v) => format!("输入码 {}", v),
                    None => String::new(),
                };
                ProbeOut {
                    ok: true,
                    display: name,
                    error: String::new(),
                    input_label,
                    controls,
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
        let val = value.clamp(0, spec_max) as u32;
        let mons = monitors();
        for m in &mons {
            let ok = unsafe { SetVCPFeature(m.h, code, val) };
            if ok != 0 {
                let rb = get_vcp(m.h, code).map(|(cur, _)| cur).unwrap_or(val as i64);
                destroy_all(&mons);
                return SetOut {
                    ok: true,
                    value: rb,
                    error: String::new(),
                };
            }
        }
        destroy_all(&mons);
        SetOut::fail("写入失败：未找到可应答的显示器")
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

pub fn probe() -> ProbeOut {
    imp::probe()
}

pub fn set(id: &str, value: i64) -> SetOut {
    imp::set(id, value)
}
