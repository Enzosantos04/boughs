//! Asks Codex about the account it is signed in to. Every function here blocks.

use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    error::AppError,
    infra::executables::{CodexExecutable, hide_console},
};

const TIMEOUT: Duration = Duration::from_secs(15);
const EXIT_TIMEOUT: Duration = Duration::from_secs(2);

/// Uses no tokens. Fails if the user is not signed in with a subscription.
pub fn rate_limits(codex: &CodexExecutable) -> Result<Value, AppError> {
    let mut command = Command::new(&codex.program);
    command
        .arg("app-server")
        .env("PATH", &codex.search_path)
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    hide_console(&mut command);
    let mut child = command.spawn().map_err(codex_error)?;
    let result = ask(&mut child);
    close(child);
    result
}

fn ask(child: &mut Child) -> Result<Value, AppError> {
    let stdin = child
        .stdin
        .as_mut()
        .ok_or_else(|| codex_error("no input"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| codex_error("no output"))?;
    let (sender, messages) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(message) = serde_json::from_str::<Value>(&line)
                && sender.send(message).is_err()
            {
                break;
            }
        }
    });

    let deadline = Instant::now() + TIMEOUT;
    let client = json!({ "name": "boughs", "version": env!("CARGO_PKG_VERSION") });
    let start = json!({ "id": 1, "method": "initialize", "params": { "clientInfo": client } });
    send(stdin, &start)?;
    answer(&messages, 1, deadline)?;
    send(stdin, &json!({ "method": "initialized" }))?;
    send(
        stdin,
        &json!({ "id": 2, "method": "account/rateLimits/read" }),
    )?;
    answer(&messages, 2, deadline)
}

fn send(stdin: &mut ChildStdin, message: &Value) -> Result<(), AppError> {
    writeln!(stdin, "{message}").map_err(codex_error)
}

/// Skips notifications, which come in between.
fn answer(messages: &Receiver<Value>, id: u32, deadline: Instant) -> Result<Value, AppError> {
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let mut message = messages.recv_timeout(left).map_err(codex_error)?;
        if message["id"] != id {
            continue;
        }
        return match message.get_mut("result") {
            Some(result) => Ok(result.take()),
            None => Err(codex_error(&message["error"]["message"])),
        };
    }
}

/// Codex exits when its input closes. `codex` may be a script that starts the
/// real program, so killing it is the last resort.
fn close(mut child: Child) {
    drop(child.stdin.take());
    let deadline = Instant::now() + EXIT_TIMEOUT;
    while Instant::now() < deadline {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn codex_error(error: impl std::fmt::Display) -> AppError {
    AppError::Internal(format!("could not read the usage of Codex: {error}"))
}

#[cfg(all(test, unix))]
mod tests {
    use std::{fs, os::unix::fs::PermissionsExt};

    use super::*;

    /// A program that answers like Codex.
    fn fake(answer: &str) -> (tempfile::TempDir, CodexExecutable) {
        let dir = tempfile::TempDir::new().unwrap();
        let program = dir.path().join("codex");
        let script = format!(
            "#!/bin/sh\nread -r start\necho '{{\"id\":1,\"result\":{{}}}}'\n\
             echo '{{\"method\":\"notice\"}}'\nread -r ready\nread -r request\n\
             echo '{answer}'\nread -r end\n"
        );
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let search_path = "/usr/bin:/bin".into();
        let codex = CodexExecutable {
            program,
            search_path,
        };
        (dir, codex)
    }

    #[test]
    fn returns_the_answer() {
        let (_dir, codex) = fake(r#"{"id":2,"result":{"rateLimits":{"primary":null}}}"#);
        assert_eq!(
            rate_limits(&codex).unwrap(),
            json!({ "rateLimits": { "primary": null } })
        );
    }

    #[test]
    fn fails_when_signed_out() {
        let (_dir, codex) = fake(r#"{"id":2,"error":{"message":"sign in first"}}"#);
        let error = rate_limits(&codex).unwrap_err().to_string();
        assert!(error.contains("sign in first"), "{error}");
    }
}
