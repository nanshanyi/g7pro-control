use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{define_class, msg_send, sel, ClassType};
use objc2_app_kit::{
    NSPanel, NSScreenSaverWindowLevel, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use tauri::WebviewWindow;

#[derive(Debug)]
struct PanelIvars;

define_class!(
    #[unsafe(super(NSPanel))]
    #[name = "HisensePanel"]
    #[ivars = PanelIvars]
    struct HisensePanel;

    unsafe impl NSObjectProtocol for HisensePanel {}

    impl HisensePanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }
    }
);

/// 把 tao 创建的 NSWindow 换成非激活 NSPanel。
///
/// macOS 26 上普通 NSWindow 即使抬高层级并设置全屏辅助行为，也不会显示在其他应用的全屏 Space；
/// 必须是不激活所属 App 的 NSPanel（nonactivatingPanel），才不会把系统拉出全屏 Space。
pub fn configure(window: &WebviewWindow) -> tauri::Result<()> {
    let ptr = window.ns_window()? as *mut NSWindow;
    // SAFETY: ptr 是当前进程主线程上有效的窗口对象；HisensePanel 无新增 ivar，实例大小一致。
    unsafe {
        objc2::ffi::object_setClass(ptr.cast::<AnyObject>(), HisensePanel::class());
        let panel = &*(ptr as *const NSPanel);
        panel.setStyleMask(panel.styleMask() | NSWindowStyleMask::NonactivatingPanel);
        // 换类跳过了 NSPanel 初始化，setStyleMask 不会同步 WindowServer 的激活阻止标记。
        let selector = sel!(_setPreventsActivation:);
        let responds: bool = msg_send![panel, respondsToSelector: selector];
        if responds {
            let _: () = msg_send![panel, _setPreventsActivation: true];
        }
        panel.setFloatingPanel(true);
        panel.setHidesOnDeactivate(false);
        panel.setReleasedWhenClosed(false);
        panel.setLevel(NSScreenSaverWindowLevel);
        let behavior = panel.collectionBehavior()
            | NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::CanJoinAllApplications
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle;
        panel.setCollectionBehavior(behavior);
    }
    Ok(())
}

/// 非激活面板直接提到最前并设为 key，不激活本应用，避免打断当前全屏 Space。
pub fn make_key(window: &WebviewWindow) {
    if let Ok(ptr) = window.ns_window() {
        // SAFETY: ptr 是主线程上有效的窗口对象。
        unsafe {
            let panel = &*(ptr as *const NSPanel);
            panel.orderFrontRegardless();
            panel.makeKeyWindow();
        }
    }
}
