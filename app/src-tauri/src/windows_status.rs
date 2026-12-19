use super::DisplayStatus;
use std::mem::size_of;
use windows::{
    core::Interface,
    Win32::{
        Devices::Display::*,
        Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS},
        Graphics::{
            Dxgi::{
                Common::{
                    DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020,
                    DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
                },
                *,
            },
            Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO, MONITORINFOEXW},
        },
    },
};

fn refresh_hz(numerator: u32, denominator: u32) -> Option<f64> {
    if numerator == 0 || denominator == 0 {
        None
    } else {
        Some(numerator as f64 / denominator as f64)
    }
}

fn mode_status(path: &DISPLAYCONFIG_PATH_INFO, modes: &[DISPLAYCONFIG_MODE_INFO]) -> DisplayStatus {
    let mut status = DisplayStatus {
        system_source: "Windows".into(),
        refresh_hz: refresh_hz(
            path.targetInfo.refreshRate.Numerator,
            path.targetInfo.refreshRate.Denominator,
        ),
        ..Default::default()
    };
    // QDC_ONLY_ACTIVE_PATHS is used without virtual-mode awareness, so modeInfoIdx is a full index.
    let index = unsafe { path.targetInfo.Anonymous.modeInfoIdx };
    if let Some(mode) = modes.get(index as usize) {
        if mode.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_TARGET
            && mode.id == path.targetInfo.id
            && mode.adapterId.LowPart == path.targetInfo.adapterId.LowPart
            && mode.adapterId.HighPart == path.targetInfo.adapterId.HighPart
        {
            let signal = unsafe { mode.Anonymous.targetMode.targetVideoSignalInfo };
            if signal.activeSize.cx > 0 && signal.activeSize.cy > 0 {
                status.width = Some(signal.activeSize.cx);
                status.height = Some(signal.activeSize.cy);
            }
            status.refresh_hz =
                refresh_hz(signal.vSyncFreq.Numerator, signal.vSyncFreq.Denominator)
                    .or(status.refresh_hz);
        }
    }
    status
}

fn current_config() -> Option<(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>)> {
    for _ in 0..3 {
        let (mut path_count, mut mode_count) = (0, 0);
        if unsafe {
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
        } != ERROR_SUCCESS
        {
            return None;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        let result = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                None,
            )
        };
        if result == ERROR_INSUFFICIENT_BUFFER {
            continue;
        }
        if result != ERROR_SUCCESS {
            return None;
        }
        paths.truncate(path_count as usize);
        modes.truncate(mode_count as usize);
        return Some((paths, modes));
    }
    None
}

fn display_mode(monitor: HMONITOR) -> Option<DisplayStatus> {
    let mut info = MONITORINFOEXW {
        monitorInfo: MONITORINFO {
            cbSize: size_of::<MONITORINFOEXW>() as u32,
            ..Default::default()
        },
        ..Default::default()
    };
    if !unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo) }.as_bool() {
        return None;
    }
    let (paths, modes) = current_config()?;
    let mut selected = None;
    for path in &paths {
        if !path.targetInfo.targetAvailable.as_bool() {
            continue;
        }
        let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            },
            ..Default::default()
        };
        if unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } != 0 {
            return None;
        }
        if source.viewGdiDeviceName.split(|v| *v == 0).next()
            != info.szDevice.split(|v| *v == 0).next()
        {
            continue;
        }
        // Clone paths share a GDI source; do not guess which physical target is the DDC monitor.
        if selected.is_some() {
            return None;
        }
        selected = Some(mode_status(path, &modes));
    }
    selected
}

fn hdr_status(monitor: HMONITOR) -> Option<bool> {
    // The output color space distinguishes HDR from SDR with Advanced Color/ACM enabled.
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    let mut selected = None;
    let mut adapter_index = 0;
    loop {
        let adapter = match unsafe { factory.EnumAdapters1(adapter_index) } {
            Ok(adapter) => adapter,
            Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(_) => return None,
        };
        adapter_index += 1;
        let mut output_index = 0;
        loop {
            let output = match unsafe { adapter.EnumOutputs(output_index) } {
                Ok(output) => output,
                Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(_) => return None,
            };
            output_index += 1;
            let desc = unsafe { output.GetDesc() }.ok()?;
            if desc.Monitor != monitor || !desc.AttachedToDesktop.as_bool() {
                continue;
            }
            if selected.is_some() {
                return None;
            }
            let output: IDXGIOutput6 = output.cast().ok()?;
            let desc = unsafe { output.GetDesc1() }.ok()?;
            selected = Some(match desc.ColorSpace {
                DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020 => true,
                DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709 => false,
                _ => return None,
            });
        }
    }
    selected
}

pub fn read(logical_monitor: isize) -> DisplayStatus {
    let monitor = HMONITOR(logical_monitor as *mut _);
    let mut status = display_mode(monitor).unwrap_or_else(|| DisplayStatus {
        system_source: "Windows".into(),
        ..Default::default()
    });
    status.hdr_enabled = hdr_status(monitor);
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_target_signal_instead_of_scaled_desktop_and_preserves_fractional_hz() {
        let mut path = DISPLAYCONFIG_PATH_INFO::default();
        path.targetInfo.id = 7;
        path.targetInfo.Anonymous.modeInfoIdx = 1;
        let mut source = DISPLAYCONFIG_MODE_INFO {
            infoType: DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE,
            ..Default::default()
        };
        source.Anonymous.sourceMode.width = 2560;
        source.Anonymous.sourceMode.height = 1440;
        let mut target = DISPLAYCONFIG_MODE_INFO {
            infoType: DISPLAYCONFIG_MODE_INFO_TYPE_TARGET,
            id: 7,
            ..Default::default()
        };
        let mut signal = DISPLAYCONFIG_VIDEO_SIGNAL_INFO::default();
        signal.activeSize.cx = 3840;
        signal.activeSize.cy = 2160;
        signal.vSyncFreq.Numerator = 144000;
        signal.vSyncFreq.Denominator = 1001;
        target.Anonymous.targetMode.targetVideoSignalInfo = signal;
        let status = mode_status(&path, &[source, target]);
        assert_eq!((status.width, status.height), (Some(3840), Some(2160)));
        assert!((status.refresh_hz.unwrap() - 143.856143856).abs() < 0.000001);
        assert!(status.freesync_enabled.is_none());
    }

    #[test]
    fn missing_or_mismatched_target_modes_do_not_reuse_another_displays_resolution() {
        let mut path = DISPLAYCONFIG_PATH_INFO::default();
        path.targetInfo.id = 7;
        path.targetInfo.refreshRate.Numerator = 60;
        path.targetInfo.refreshRate.Denominator = 1;
        path.targetInfo.Anonymous.modeInfoIdx = u32::MAX;
        let status = mode_status(&path, &[]);
        assert!(status.width.is_none());
        assert_eq!(status.refresh_hz, Some(60.0));

        path.targetInfo.Anonymous.modeInfoIdx = 0;
        let mut other_target = DISPLAYCONFIG_MODE_INFO {
            infoType: DISPLAYCONFIG_MODE_INFO_TYPE_TARGET,
            id: 8,
            ..Default::default()
        };
        other_target
            .Anonymous
            .targetMode
            .targetVideoSignalInfo
            .activeSize
            .cx = 1920;
        other_target
            .Anonymous
            .targetMode
            .targetVideoSignalInfo
            .activeSize
            .cy = 1080;
        let status = mode_status(&path, &[other_target]);
        assert!(status.width.is_none());
        assert_eq!(status.refresh_hz, Some(60.0));

        other_target.id = 7;
        other_target.adapterId.LowPart = 42;
        assert!(mode_status(&path, &[other_target]).width.is_none());
    }
}
