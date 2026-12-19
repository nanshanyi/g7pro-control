use windows::{
    core::Result,
    Win32::{
        Foundation::HWND,
        Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
            DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWM_WINDOW_CORNER_PREFERENCE,
        },
        UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow},
    },
};

pub fn configure(hwnd: HWND) -> Result<()> {
    unsafe {
        // These attributes are supported by Windows 11; older systems keep their existing frame.
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&DWMWA_COLOR_NONE as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&DWMWCP_ROUND as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            std::mem::size_of_val(&DWMWCP_ROUND) as u32,
        )
    }
}

pub fn foreground_is_tray() -> bool {
    let mut class = [0u16; 128];
    let len = unsafe { GetClassNameW(GetForegroundWindow(), &mut class) };
    if len <= 0 {
        return false;
    }
    matches!(
        String::from_utf16_lossy(&class[..len as usize]).as_str(),
        "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "NotifyIconOverflowWindow"
            | "TopLevelWindowForOverflowXamlIsland"
    )
}
