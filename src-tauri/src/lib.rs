pub mod controllers;
pub mod domain;
pub mod error;
pub mod infra;
pub mod repositories;
pub mod services;

use controllers::{
    agent_controller, diff_controller, program_controller, project_controller, session_controller,
    usage_controller,
};
use error::AppError;
use infra::database;
use repositories::{
    project_repository::ProjectRepository, session_repository::SessionRepository,
    usage_repository::UsageRepository,
};
use services::{
    project_service::ProjectService, session_service::SessionService, usage_service::UsageService,
    worktree_service::WorktreeService,
};
use std::sync::Arc;
use tauri::{App, Emitter, Manager, RunEvent, WebviewWindowBuilder, webview::PageLoadEvent};
use tokio::sync::watch;

/// Tells the interface to read the sessions again.
const SESSIONS_CHANGED: &str = "sessions-changed";
/// Tells the interface to read the usage of Claude again.
const USAGE_CHANGED: &str = "usage-changed";

pub fn run() {
    let mut context = tauri::generate_context!();
    if cfg!(debug_assertions) {
        // Its own data, so that developing Boughs does not touch the sessions of
        // the installed app.
        context.config_mut().identifier.push_str(".dev");
    }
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
            program_controller::check_programs,
            project_controller::get_project,
            project_controller::open_project,
            project_controller::list_projects,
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
            usage_controller::get_claude_usage,
            usage_controller::get_codex_usage,
        ])
        .build(context)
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
    let worktrees = Arc::new(WorktreeService::new(data_dir.join("worktrees")));
    let (projects, usage, sessions) = tauri::async_runtime::block_on(async {
        let pool = database::open(&data_dir.join("boughs.db")).await?;
        let projects = ProjectService::new(ProjectRepository::new(pool.clone()), worktrees.clone());
        let usage = Arc::new(UsageService::new(UsageRepository::new(pool.clone())));
        let sessions =
            SessionService::start(SessionRepository::new(pool), worktrees, usage.clone()).await?;
        Ok((projects, usage, sessions))
    })
    .map_err(|error: AppError| error.to_string())?;
    app.manage(projects);

    forward(app, sessions.changes(), SESSIONS_CHANGED);
    forward(app, usage.changes(), USAGE_CHANGED);
    app.manage(usage);
    app.manage(sessions);

    // The window has `create: false` in tauri.conf.json: it only opens once the state is ready.
    for window in &app.config().app.windows {
        WebviewWindowBuilder::from_config(app.handle(), window)?.build()?;
    }
    Ok(())
}

/// Sends an event to the interface at each change.
fn forward(app: &App, mut changes: watch::Receiver<()>, event: &'static str) {
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        while changes.changed().await.is_ok() {
            let _ = handle.emit(event, ());
        }
    });
}
