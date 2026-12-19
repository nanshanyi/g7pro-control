use serde::Serialize;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

#[derive(Default)]
pub struct UpdateState(Mutex<Pending>);

#[derive(Default)]
struct Pending {
    busy: bool,
    update: Option<Update>,
    bytes: Option<Vec<u8>>,
}

impl Pending {
    fn ensure_idle(&self) -> Result<(), String> {
        if self.busy {
            Err("正在处理更新，请稍候".into())
        } else {
            Ok(())
        }
    }

    fn matching_update(&self, version: &str) -> Result<&Update, String> {
        self.update
            .as_ref()
            .filter(|update| update.version == version)
            .ok_or_else(|| "更新信息已失效，请重新检查".into())
    }
}

#[derive(Serialize)]
pub struct UpdateInfo {
    version: Option<String>,
    release_available: bool,
}

fn error_text(error: Error) -> String {
    match error {
        Error::TargetNotFound(_) | Error::TargetsNotFound(_) => "当前平台暂无对应的更新包".into(),
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => "更新包签名校验失败，已取消更新".into(),
        other => other.to_string(),
    }
}

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    state: State<'_, UpdateState>,
) -> Result<UpdateInfo, String> {
    {
        let mut pending = state.0.lock().unwrap_or_else(|e| e.into_inner());
        pending.ensure_idle()?;
        pending.busy = true;
        pending.update = None;
        pending.bytes = None;
    }
    let result = async {
        app.updater_builder()
            .timeout(Duration::from_secs(30))
            .build()?
            .check()
            .await
    }
    .await;
    let mut pending = state.0.lock().unwrap_or_else(|e| e.into_inner());
    pending.busy = false;
    match result {
        Ok(update) => {
            let version = update.as_ref().map(|update| update.version.clone());
            pending.update = update.map(|mut update| {
                update.timeout = Some(Duration::from_secs(300));
                update
            });
            Ok(UpdateInfo {
                version,
                release_available: true,
            })
        }
        // GitHub 在首个更新发布之前返回非成功状态，插件将其归为 ReleaseNotFound。
        Err(Error::ReleaseNotFound) => Ok(UpdateInfo {
            version: None,
            release_available: false,
        }),
        Err(error) => Err(error_text(error)),
    }
}

#[tauri::command]
pub async fn download_update(version: String, state: State<'_, UpdateState>) -> Result<(), String> {
    let update = {
        let mut pending = state.0.lock().unwrap_or_else(|e| e.into_inner());
        pending.ensure_idle()?;
        let update = pending.matching_update(&version)?.clone();
        pending.busy = true;
        pending.bytes = None;
        update
    };
    let result = update.download(|_, _| {}, || {}).await;
    let mut pending = state.0.lock().unwrap_or_else(|e| e.into_inner());
    pending.busy = false;
    pending.bytes = Some(result.map_err(error_text)?);
    Ok(())
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    version: String,
    state: State<'_, UpdateState>,
) -> Result<(), String> {
    let (update, bytes) = {
        let mut pending = state.0.lock().unwrap_or_else(|e| e.into_inner());
        pending.ensure_idle()?;
        pending.matching_update(&version)?;
        let bytes = pending
            .bytes
            .take()
            .ok_or_else(|| "更新包尚未下载，请重新检查".to_string())?;
        let update = pending.update.take().unwrap();
        pending.busy = true;
        (update, bytes)
    };
    let result = tauri::async_runtime::spawn_blocking(move || update.install(bytes))
        .await
        .map_err(|error| error.to_string())
        .and_then(|result| result.map_err(error_text));
    state.0.lock().unwrap_or_else(|e| e.into_inner()).busy = false;
    result?;
    app.restart();
}
