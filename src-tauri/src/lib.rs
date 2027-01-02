pub mod controllers;
pub mod domain;
pub mod error;
pub mod infra;
pub mod repositories;
pub mod services;

use controllers::{
    agent_controller, diff_controller, file_controller, look_controller, notification_controller,
    program_controller, project_controller, session_controller, settings_controller,
    theme_controller, token_controller, update_controller, usage_controller, worktree_controller,
};
use error::AppError;
use infra::database;
use repositories::{
    project_repository::ProjectRepository, session_repository::SessionRepository,
    settings_repository::SettingsRepository, task_repository::TaskRepository,
    theme_repository::ThemeRepository, token_repository::TokenRepository,
    usage_repository::UsageRepository,
};
use services::{
    claude_service::ClaudeService, file_service::FileService,
    notification_service::NotificationService, orchestration_service,
    project_service::ProjectService, session_service::SessionService,
    settings_service::SettingsService, theme_service::ThemeService, token_service::TokenService,
    usage_service::UsageService, worktree_service::WorktreeService,
};
use std::{fs, sync::Arc, time::Duration};
use tauri::{
    App, AppHandle, Emitter, Manager, RunEvent, WebviewWindow, WebviewWindowBuilder,
    webview::PageLoadEvent,
};
use tokio::sync::watch;

/// Tells the interface to read the sessions again.
const SESSIONS_CHANGED: &str = "sessions-changed";
/// Tells the interface to read the usage of Claude again.
const USAGE_CHANGED: &str = "usage-changed";
/// Shown in the notifications, which only take it from a file.
const LOGO: &[u8] = include_bytes!("../icons/128x128@2x.png");
/// How long the interface has to show the window.
const SHOW_LIMIT: Duration = Duration::from_secs(5);

pub fn run() {
    let mut context = tauri::generate_context!();
    if cfg!(debug_assertions) {
        // Its own data, so that developing Boughs does not touch the sessions of
        // the installed app.
        context.config_mut().identifier.push_str(".dev");
    }
    let builder = tauri::Builder::default();
    // macOS already does this. Two copies would share the database, and each one
    // would mark the sessions of the other as ended. It must be the first plugin.
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        notification_controller::bring_forward(app);
    }));
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(setup)
        .on_page_load(|webview, payload| {
            // Reloading the page loses the terminals; without this, the processes would be orphaned.
            if payload.event() == PageLoadEvent::Started {
                webview.state::<Arc<SessionService>>().stop_all();
                webview
                    .state::<Arc<NotificationService>>()
                    .set_on_screen(None);
            }
        })
        .invoke_handler(tauri::generate_handler![
            agent_controller::list_agents,
            program_controller::check_programs,
            program_controller::install_claude,
            program_controller::is_signed_in,
            program_controller::sign_in,
            project_controller::get_project,
            project_controller::open_project,
            project_controller::list_projects,
            project_controller::list_suggested_projects,
            project_controller::remove_project,
            project_controller::restore_project,
            project_controller::reorder_projects,
            session_controller::create_session,
            session_controller::resume_session,
            session_controller::attach_session,
            session_controller::list_sessions,
            session_controller::write_session,
            session_controller::resize_session,
            session_controller::stop_session,
            session_controller::remove_session,
            session_controller::restore_session,
            diff_controller::get_diff,
            diff_controller::get_file_diff,
            diff_controller::merge_session,
            file_controller::find_paths,
            file_controller::read_path,
            file_controller::read_image,
            file_controller::open_path,
            file_controller::reveal_path,
            token_controller::get_token_report,
            token_controller::get_session_totals,
            usage_controller::get_claude_usage,
            usage_controller::get_codex_usage,
            notification_controller::set_session_on_screen,
            settings_controller::get_settings,
            settings_controller::save_settings,
            theme_controller::list_themes,
            theme_controller::save_theme,
            theme_controller::delete_theme,
            theme_controller::export_theme,
            theme_controller::import_theme,
            look_controller::list_fonts,
            look_controller::import_terminal_look,
            worktree_controller::get_worktree_folder,
            worktree_controller::open_worktree_folder,
            worktree_controller::list_worktrees,
            worktree_controller::delete_worktree,
            update_controller::find_update,
            update_controller::install_update,
        ])
        .build(context)
        .expect("failed to start Tauri")
        .run(|app, event| {
            if matches!(event, RunEvent::Exit) {
                tauri::async_runtime::block_on(end_sessions(app));
            }
        });
}

/// For when the app is about to close.
async fn end_sessions(app: &AppHandle) {
    // If it fails, the next startup marks them, with a later time.
    let _ = app.state::<Arc<SessionService>>().shutdown().await;
    app.state::<Arc<ClaudeService>>().cancel_sign_in();
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    let worktrees = Arc::new(WorktreeService::new(data_dir.join("worktrees")));
    let claude = Arc::new(ClaudeService::default());
    let (
        projects,
        settings,
        themes,
        notifier,
        notifications,
        usage,
        tokens,
        sessions,
        tasks,
        inbox,
    ) = tauri::async_runtime::block_on(async {
        let pool = database::open(&data_dir.join("boughs.db")).await?;
        let projects = ProjectService::new(ProjectRepository::new(pool.clone()), worktrees.clone());
        let settings = SettingsService::load(SettingsRepository::new(pool.clone())).await?;
        let settings = Arc::new(settings);
        let themes = ThemeService::new(ThemeRepository::new(pool.clone()));
        let (notifier, notifications) = NotificationService::new(settings.clone());
        let notifier = Arc::new(notifier);
        let usage = UsageService::new(UsageRepository::new(pool.clone()), notifier.clone());
        let usage = Arc::new(usage);
        let tokens = TokenService::new(
            TokenRepository::new(pool.clone()),
            SessionRepository::new(pool.clone()),
        );
        let tasks = TaskRepository::new(pool.clone());
        let (sessions, inbox) = SessionService::start(
            SessionRepository::new(pool),
            worktrees,
            claude.clone(),
            settings.clone(),
            usage.clone(),
            notifier.clone(),
        )
        .await?;
        Ok((
            projects,
            settings,
            themes,
            notifier,
            notifications,
            usage,
            tokens,
            sessions,
            tasks,
            inbox,
        ))
    })
    .map_err(|error: AppError| error.to_string())?;
    app.manage(claude);
    app.manage(projects);
    app.manage(settings);
    app.manage(themes);
    app.manage(notifier);
    app.manage(FileService::new(std::env::home_dir()));

    forward(app, sessions.changes(), SESSIONS_CHANGED);
    forward(app, usage.changes(), USAGE_CHANGED);
    app.manage(usage);
    app.manage(tokens);
    let sessions = Arc::new(sessions);
    tauri::async_runtime::spawn(orchestration_service::serve(sessions.clone(), tasks, inbox));
    app.manage(sessions);
    let logo = data_dir.join("logo.png");
    // Without it, the notifications only lose the image.
    let _ = fs::write(&logo, LOGO);
    notification_controller::show(app.handle(), logo, notifications);

    // The window has `create: false` in tauri.conf.json: it only opens once the state is ready.
    for window in &app.config().app.windows {
        let window = WebviewWindowBuilder::from_config(app.handle(), window)?.build()?;
        tauri::async_runtime::spawn(show_late(window));
    }
    Ok(())
}

/// The interface shows the window, once it is in the theme of the user. If the
/// interface fails, the window appears anyway: without it, the app seems not to open.
async fn show_late(window: WebviewWindow) {
    tokio::time::sleep(SHOW_LIMIT).await;
    if !window.is_visible().unwrap_or(false) {
        let _ = window.show();
    }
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
