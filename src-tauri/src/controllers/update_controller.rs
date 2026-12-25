use tauri::{AppHandle, ipc::Channel};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::error::AppError;

/// The version of the update, if there is one.
#[tauri::command]
pub async fn find_update(app: AppHandle) -> Result<Option<String>, AppError> {
    Ok(find(&app).await?.map(|update| update.version))
}

/// Downloads the update, checks its signature, replaces the app and opens it
/// again. `progress` goes from 0 to 100. If it fails, the app stays as it was,
/// except that on Windows the sessions may have ended.
#[tauri::command]
pub async fn install_update(app: AppHandle, progress: Channel<u64>) -> Result<(), AppError> {
    let Some(update) = find(&app).await? else {
        return Ok(());
    };
    let mut downloaded = 0;
    let mut shown = 0;
    let on_chunk = |chunk: usize, total: Option<u64>| {
        downloaded += chunk as u64;
        let percent = total.map_or(0, |total| downloaded * 100 / total.max(1));
        if percent > shown {
            shown = percent;
            let _ = progress.send(percent);
        }
    };
    let package = update.download(on_chunk, || {}).await.map_err(failed)?;
    if cfg!(windows) {
        // There, `install` opens the installer and exits at once, without
        // `RunEvent::Exit`. The installer opens the new version.
        crate::end_sessions(&app).await;
    }
    update.install(package).map_err(failed)?;
    // Goes through `RunEvent::Exit`, which ends the sessions.
    app.request_restart();
    Ok(())
}

async fn find(app: &AppHandle) -> Result<Option<Update>, AppError> {
    // While developing, the version says nothing about the code.
    if cfg!(debug_assertions) {
        return Ok(None);
    }
    let updater = app.updater().map_err(failed)?;
    updater.check().await.map_err(failed)
}

fn failed(error: tauri_plugin_updater::Error) -> AppError {
    AppError::Update(error.to_string())
}
