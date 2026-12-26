//! Installs and updates Claude Code. Every function here blocks for minutes.

use std::process::{Command, Stdio};

use crate::{
    error::AppError,
    infra::executables::{self, hide_console},
};

/// The commands of https://code.claude.com/docs/en/setup. They install in the
/// user's folder, without an administrator.
#[cfg(not(windows))]
const INSTALLER: (&str, &[&str]) = (
    "bash",
    // Without `pipefail`, a failed download would look like a success.
    &[
        "-c",
        "set -o pipefail; curl -fsSL https://claude.ai/install.sh | bash",
    ],
);
#[cfg(windows)]
const INSTALLER: (&str, &[&str]) = (
    "powershell",
    &[
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        "$ErrorActionPreference = 'Stop'; irm https://claude.ai/install.ps1 | iex",
    ],
);

/// Lines of the output that go in the error.
const ERROR_LINES: usize = 3;

pub fn install_claude() -> Result<(), AppError> {
    let (program, args) = INSTALLER;
    let mut command = Command::new(program);
    command.args(args).env("PATH", executables::search_path());
    run(command)
}

/// The way it was installed decides how it updates itself.
pub fn update_claude() -> Result<(), AppError> {
    let (program, search_path) = executables::locate_claude()?;
    let mut command = Command::new(program);
    command.arg("update").env("PATH", search_path);
    run(command)
}

fn run(mut command: Command) -> Result<(), AppError> {
    command.stdin(Stdio::null());
    hide_console(&mut command);
    let output = command
        .output()
        .map_err(|error| AppError::ClaudeInstall(error.to_string()))?;
    if output.status.success() {
        return Ok(());
    }
    let error = [&output.stderr, &output.stdout]
        .map(|text| last_lines(&String::from_utf8_lossy(text)))
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or_else(|| output.status.to_string());
    Err(AppError::ClaudeInstall(error))
}

fn last_lines(text: &str) -> String {
    let lines: Vec<_> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    lines[lines.len().saturating_sub(ERROR_LINES)..].join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_end_of_the_output() {
        assert_eq!(last_lines("a\n\n b\nc\nd\n"), "b c d");
        assert_eq!(last_lines("a"), "a");
        assert_eq!(last_lines(" \n"), "");
    }

    #[cfg(unix)]
    #[test]
    fn tells_why_it_failed() {
        let shell = |script: &str| {
            let mut command = Command::new("sh");
            command.args(["-c", script]);
            run(command)
        };
        assert!(shell("echo done").is_ok());
        let error = shell("echo progress; echo no network >&2; exit 6").unwrap_err();
        assert!(matches!(error, AppError::ClaudeInstall(text) if text == "no network"));
        let error = shell("echo only here; exit 1").unwrap_err();
        assert!(matches!(error, AppError::ClaudeInstall(text) if text == "only here"));
    }
}
