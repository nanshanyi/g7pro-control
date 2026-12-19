use auto_launch::{AutoLaunch, AutoLaunchBuilder, MacOSLaunchMode};
use smappservice_rs::{AppService, ServiceStatus, ServiceType};
use tauri::AppHandle;

pub struct MacAutostart {
    legacy: AutoLaunch,
    bundled: bool,
    native: bool,
}

impl MacAutostart {
    pub fn new(app: &AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        let executable = std::env::current_exe()?;
        let bundled = executable
            .ancestors()
            .any(|path| path.extension().is_some_and(|ext| ext == "app"));
        let legacy = AutoLaunchBuilder::new()
            .set_app_name(&app.package_info().name)
            .set_app_path(&executable.to_string_lossy())
            .set_macos_launch_mode(MacOSLaunchMode::LaunchAgent)
            .set_bundle_identifiers(&[&app.config().identifier])
            .build()?;
        let major = std::process::Command::new("/usr/bin/sw_vers")
            .arg("-productVersion")
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| {
                String::from_utf8(output.stdout)
                    .ok()?
                    .trim()
                    .split('.')
                    .next()?
                    .parse::<u32>()
                    .ok()
            });
        Ok(Self {
            legacy,
            bundled,
            native: bundled && major.is_some_and(|major| major >= 13),
        })
    }

    pub fn is_enabled(&self) -> Result<bool, String> {
        if self.native && AppService::new(ServiceType::MainApp).status() == ServiceStatus::Enabled {
            return Ok(true);
        }
        self.legacy.is_enabled().map_err(|e| e.to_string())
    }

    pub fn enable(&self) -> Result<(), String> {
        if !self.native {
            return self.legacy.enable().map_err(|e| e.to_string());
        }
        let service = AppService::new(ServiceType::MainApp);
        match service.status() {
            ServiceStatus::NotRegistered | ServiceStatus::NotFound => {
                service.register().map_err(|e| e.to_string())?;
            }
            ServiceStatus::Enabled | ServiceStatus::RequiresApproval => {}
        }
        if service.status() != ServiceStatus::Enabled {
            return Err("请在系统设置 → 通用 → 登录项中允许 Hisense Monitor Control".into());
        }
        self.legacy.disable().map_err(|e| e.to_string())
    }

    pub fn disable(&self) -> Result<(), String> {
        if self.native {
            let service = AppService::new(ServiceType::MainApp);
            if matches!(
                service.status(),
                ServiceStatus::Enabled | ServiceStatus::RequiresApproval
            ) {
                service.unregister().map_err(|e| e.to_string())?;
            }
        }
        self.legacy.disable().map_err(|e| e.to_string())
    }

    pub fn migrate(&self) -> Result<(), String> {
        // 开发运行不迁移；旧注册只在新方式成功启用后移除。
        if self.bundled && self.legacy.is_enabled().map_err(|e| e.to_string())? {
            self.enable()?;
        }
        Ok(())
    }
}
