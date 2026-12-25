pub mod controllers;
pub mod domain;
pub mod error;
pub mod infra;
pub mod services;

use controllers::{agent_controller, session_controller};
use services::session_service::SessionService;
use tauri::{Manager, webview::PageLoadEvent};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(SessionService::default())
        .on_page_load(|webview, payload| {
            // Recarregar a página perde os terminais; sem isto, os processos ficariam órfãos.
            if payload.event() == PageLoadEvent::Started {
                webview.state::<SessionService>().stop_all();
            }
        })
        .invoke_handler(tauri::generate_handler![
            agent_controller::list_agents,
            session_controller::create_session,
            session_controller::list_sessions,
            session_controller::write_session,
            session_controller::resize_session,
            session_controller::stop_session,
        ])
        .run(tauri::generate_context!())
        .expect("falha ao iniciar o Tauri");
}
