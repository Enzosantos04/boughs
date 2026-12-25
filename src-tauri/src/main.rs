// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use boughs_lib::infra::{claude::TOKEN_VAR, status_line};

fn main() {
    let mut arguments = std::env::args().skip(1);
    // Claude Code runs it this way, many times during a session.
    if arguments.next().as_deref() == Some(status_line::ARGUMENT) {
        let token = std::env::var(TOKEN_VAR).unwrap_or_default();
        let url = arguments.next().unwrap_or_default();
        let quiet = arguments.next().as_deref() == Some(status_line::QUIET);
        return status_line::forward(&url, &token, quiet);
    }
    boughs_lib::run()
}
