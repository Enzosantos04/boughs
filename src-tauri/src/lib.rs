pub mod controllers;
pub mod domain;
pub mod error;
pub mod infra;
pub mod repositories;
pub mod services;

use controllers::{agent_controller, diff_controller, project_controller, session_controller};
use error::AppError;
use infra::database;
use repositories::session_repository::SessionRepository;
use services::{session_service::SessionService, worktree_service::WorktreeService};
use tauri::{App, Emitter, Manager, RunEvent, WebviewWindowBuilder, webview::PageLoadEvent};

/// Tells the interface to read the sessions again.
const SESSIONS_CHANGED: &str = "sessions-changed";

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(setup)
        .on_page_load(|webview, payload| {
            // Reloading the page loses the terminals; without this, the processes would be orphaned.
            if payload.event() == PageLoadEvent::Started {
                webview.state::<SessionService>().stop_all();
            }
        })
        .invoke_handler(tauri::generate_handler![
            agent_controller::list_agents,
            project_controller::get_project,
            session_controller::create_session,
            session_controller::resume_session,
            session_controller::list_sessions,
            session_controller::write_session,
            session_controller::resize_session,
            session_controller::stop_session,
            session_controller::remove_session,
            session_controller::restore_session,
            diff_controller::get_diff,
            diff_controller::get_file_diff,
            diff_controller::merge_session,
        ])
        .build(tauri::generate_context!())
        .expect("failed to start Tauri")
        .run(|app, event| {
            if matches!(event, RunEvent::Exit) {
                // If it fails, the next startup marks them, with a later time.
                let sessions = app.state::<SessionService>();
                let _ = tauri::async_runtime::block_on(sessions.shutdown());
            }
        });
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    let worktrees = WorktreeService::new(data_dir.join("worktrees"));
    let sessions = tauri::async_runtime::block_on(async {
        let pool = database::open(&data_dir.join("boughs.db")).await?;
        SessionService::start(SessionRepository::new(pool), worktrees).await
    })
    .map_err(|error: AppError| error.to_string())?;

    let mut changes = sessions.changes();
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        while changes.changed().await.is_ok() {
            let _ = handle.emit(SESSIONS_CHANGED, ());
        }
    });
    app.manage(sessions);

    // The window has `create: false` in tauri.conf.json: it only opens once the state is ready.
    for window in &app.config().app.windows {
        WebviewWindowBuilder::from_config(app.handle(), window)?.build()?;
    }
    Ok(())
}
