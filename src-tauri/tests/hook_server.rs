use std::{process::Stdio, time::Duration};

use boughs_lib::{
    domain::{
        hook::{HookEvent, HookNotice, SessionReport},
        session::SessionId,
    },
    infra::{claude::TOKEN_VAR, hook_server::HookServer, status_line},
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    process::Command,
    sync::mpsc::Receiver,
    time::timeout,
};
use uuid::Uuid;

/// Returns the status code.
async fn post(url: &str, token: &str, body: &str) -> u16 {
    let (address, path) = url
        .strip_prefix("http://")
        .and_then(|url| url.split_once('/'))
        .unwrap();
    let mut stream = TcpStream::connect(address).await.unwrap();
    let request = format!(
        "POST /{path} HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    response.split(' ').nth(1).unwrap().parse().unwrap()
}

fn body(event: &str, fields: Value) -> String {
    let mut body = json!({ "hook_event_name": event, "session_id": Uuid::nil(), "cwd": "/a" });
    body.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    body.to_string()
}

async fn next_report(
    reports: &mut Receiver<(SessionId, SessionReport)>,
) -> (SessionId, SessionReport) {
    timeout(Duration::from_secs(5), reports.recv())
        .await
        .expect("timed out")
        .unwrap()
}

async fn next(reports: &mut Receiver<(SessionId, SessionReport)>) -> (SessionId, HookNotice) {
    match next_report(reports).await {
        (id, SessionReport::Notice(notice)) => (id, notice),
        report => panic!("{report:?}"),
    }
}

#[tokio::test]
async fn forwards_the_notices_of_each_session() {
    let (server, mut notices) = HookServer::start().await.unwrap();
    let (first, second) = (SessionId::generate(), SessionId::generate());
    let (to_first, to_second) = (server.open(first), server.open(second));
    assert!(to_first.url.starts_with("http://127.0.0.1:"));

    let failure = body("StopFailure", json!({ "error": "rate_limit" }));
    assert_eq!(post(&to_first.url, &to_first.token, &failure).await, 200);
    let (id, notice) = next(&mut notices).await;
    assert_eq!(id, first);
    let reason = "rate_limit".into();
    assert_eq!(notice.event, HookEvent::TurnFailed { reason });

    let request = body(
        "PermissionRequest",
        json!({ "agent_id": "sub", "tool_name": "Bash", "tool_input": { "command": "ls" } }),
    );
    assert_eq!(post(&to_second.url, &to_second.token, &request).await, 200);
    let (id, notice) = next(&mut notices).await;
    assert_eq!(id, second);
    assert_eq!(notice.agent_id.as_deref(), Some("sub"));
    let HookEvent::PermissionRequested(tool) = notice.event else {
        panic!("{:?}", notice.event);
    };
    assert_eq!(tool.detail("/a").as_deref(), Some("ls"));
}

#[tokio::test]
async fn rejects_notices_without_the_token_of_the_session() {
    let (server, mut notices) = HookServer::start().await.unwrap();
    let (first, second) = (SessionId::generate(), SessionId::generate());
    let (to_first, to_second) = (server.open(first), server.open(second));
    let stop = body("Stop", json!({}));

    assert_eq!(post(&to_first.url, "", &stop).await, 401);
    assert_eq!(post(&to_first.url, &to_second.token, &stop).await, 401);
    assert_eq!(post(&to_first.url, &to_first.token, "{").await, 400);
    server.close(first);
    assert_eq!(post(&to_first.url, &to_first.token, &stop).await, 401);

    // An unknown event is accepted, so that Claude Code shows no error, but goes nowhere.
    let unknown = body("Notification", json!({}));
    assert_eq!(post(&to_second.url, &to_second.token, &unknown).await, 200);
    assert!(notices.try_recv().is_err());
}

/// Runs the app the way Claude Code runs a status line.
#[tokio::test]
async fn forwards_the_usage_and_keeps_the_data_for_the_status_line() {
    let (server, mut reports) = HookServer::start().await.unwrap();
    let id = SessionId::generate();
    let to = server.open(id);
    let run = async |token: &str, status: String| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_Boughs"))
            .args([status_line::ARGUMENT, &to.status_url])
            .env(TOKEN_VAR, token)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(status.as_bytes()).await.unwrap();
        drop(stdin);
        let output = child.wait_with_output().await.unwrap();
        assert!(output.status.success());
        assert_eq!(String::from_utf8(output.stdout).unwrap(), status);
    };

    let limit = json!({ "used_percentage": 16, "resets_at": 1_798_248_000 });
    let status = json!({ "rate_limits": { "five_hour": limit } }).to_string();
    run(&to.token, status.clone()).await;
    let (from, report) = next_report(&mut reports).await;
    assert_eq!(from, id);
    let SessionReport::Usage(windows) = report else {
        panic!("{report:?}");
    };
    assert_eq!((windows[0].minutes, windows[0].used_percent), (300, 16.0));

    // Nothing to tell before the first response, and nothing without the token.
    run(&to.token, json!({ "model": {} }).to_string()).await;
    run("", status.clone()).await;
    assert!(reports.try_recv().is_err());

    // The status line of the user must work even if Boughs is gone.
    server.close(id);
    run(&to.token, status).await;
}

/// Claude Code uses one or the other, and does not say which.
#[cfg(windows)]
#[tokio::test]
async fn runs_the_status_line_in_git_bash_and_in_powershell() {
    use std::{env, fs, path::Path};

    let (server, mut reports) = HookServer::start().await.unwrap();
    let to = server.open(SessionId::generate());
    let app = Path::new(env!("CARGO_BIN_EXE_Boughs"));
    let path = env::var_os("PATH").unwrap();
    let folders = env::split_paths(&path).chain([app.parent().unwrap().to_path_buf()]);
    let path = env::join_paths(folders).unwrap();

    let limit = json!({ "used_percentage": 16, "resets_at": 1_798_248_000 });
    let status = json!({ "rate_limits": { "five_hour": limit } }).to_string();
    let user = tempfile::TempDir::new().unwrap();
    let project = tempfile::TempDir::new().unwrap();
    // `sort` exists in both and prints the only line it gets.
    let settings = json!({ "statusLine": { "type": "command", "command": "sort" } });
    fs::write(user.path().join("settings.json"), settings.to_string()).unwrap();

    let bash = ("C:/Program Files/Git/bin/bash.exe", vec!["-c"]);
    let powershell = ("powershell.exe", vec!["-NoProfile", "-Command"]);
    for (shell, arguments) in [bash, powershell] {
        for (config, expected) in [(None, ""), (Some(user.path()), status.as_str())] {
            let setting = status_line::setting(config, project.path(), &to.status_url).unwrap();
            // Here, the program that runs is the test.
            let (_, command) = setting["command"]
                .as_str()
                .unwrap()
                .split_once(' ')
                .unwrap();
            let mut child = Command::new(shell)
                .args(&arguments)
                .arg(format!("Boughs {command}"))
                .env("PATH", &path)
                .env(TOKEN_VAR, &to.token)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut stdin = child.stdin.take().unwrap();
            stdin.write_all(status.as_bytes()).await.unwrap();
            drop(stdin);
            let output = timeout(Duration::from_secs(30), child.wait_with_output());
            let output = output.await.expect("timed out").unwrap();
            let text = String::from_utf8(output.stdout).unwrap();
            assert_eq!(text.trim(), expected, "{shell}: {command}");
            let (_, report) = next_report(&mut reports).await;
            assert!(matches!(report, SessionReport::Usage(_)), "{shell}");
        }
    }
}
