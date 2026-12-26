#![cfg(unix)]

use boughs_lib::{error::AppError, services::claude_service::ClaudeService};

/// Downloads the real Claude Code. So that it does not touch the one of the user,
/// it only runs in a home folder without it:
/// `HOME=/empty/folder SHELL=/bin/sh PATH=/usr/bin:/bin <test program> --ignored`
#[tokio::test]
#[ignore = "downloads Claude Code to the home folder"]
async fn installs_the_real_claude() {
    let claude = ClaudeService::default();
    let missing = claude.executable().await;
    assert!(
        matches!(missing, Err(AppError::ExecutableNotFound("claude"))),
        "Claude Code is already installed"
    );

    claude.install().await.unwrap();
    let program = &claude.executable().await.unwrap().program;
    assert!(program.starts_with(std::env::home_dir().unwrap()));
}
