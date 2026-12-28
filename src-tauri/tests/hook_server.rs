use std::{process::Stdio, time::Duration};

use boughs_lib::{
    domain::{
        hook::{HookEvent, HookNotice, SessionReport},
        orchestration::{ToolAccess, ToolCall},
        session::{Outcome, SessionId},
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
    send(url, token, body).await.0
}

/// Returns the status code and the body.
async fn send(url: &str, token: &str, body: &str) -> (u16, String) {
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
    let status = response.split(' ').nth(1).unwrap().parse().unwrap();
    let (_, body) = response.split_once("\r\n\r\n").unwrap();
    (status, body.to_string())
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
    let (server, mut notices, _calls) = HookServer::start().await.unwrap();
    let (first, second) = (SessionId::generate(), SessionId::generate());
    let (to_first, to_second) = (server.open(first, None), server.open(second, None));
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

    let task = |status, command| json!({ "type": "shell", "status": status, "command": command });
    let tasks = [task("running", "npm test"), task("completed", "ls")];
    let stop = body(
        "Stop",
        json!({ "last_assistant_message": "ok", "background_tasks": tasks }),
    );
    assert_eq!(post(&to_first.url, &to_first.token, &stop).await, 200);
    let (_, notice) = next(&mut notices).await;
    let expected = HookEvent::TurnFinished {
        message: Some("ok".into()),
        background: vec!["npm test".into()],
        subagents: Vec::new(),
    };
    assert_eq!(notice.event, expected);
}

#[tokio::test]
async fn tells_when_a_subagent_starts_and_ends() {
    let (server, mut notices, _calls) = HookServer::start().await.unwrap();
    let to = server.open(SessionId::generate(), None);
    let agent = json!({ "agent_id": "a1", "agent_type": "Explore" });
    let input = json!({ "description": "Read the docs", "subagent_type": "Explore" });
    let response = json!({ "status": "async_launched", "agentId": "a1" });
    let call = json!({ "tool_name": "Agent", "tool_input": input, "tool_response": response });
    let task = json!({ "id": "a1", "type": "subagent", "status": "running" });
    for (event, fields) in [
        ("SubagentStart", agent.clone()),
        ("PostToolUse", call),
        ("Stop", json!({ "background_tasks": [task] })),
        ("SubagentStop", agent),
    ] {
        assert_eq!(post(&to.url, &to.token, &body(event, fields)).await, 200);
    }
    let started = next(&mut notices).await.1;
    assert_eq!(started.agent_id.as_deref(), Some("a1"));
    let kind = "Explore".into();
    assert_eq!(started.event, HookEvent::SubagentStarted { kind });
    let HookEvent::SubagentLaunched {
        id, in_background, ..
    } = next(&mut notices).await.1.event
    else {
        panic!("not launched");
    };
    assert_eq!((id.as_str(), in_background), ("a1", true));
    let HookEvent::TurnFinished { subagents, .. } = next(&mut notices).await.1.event else {
        panic!("not finished");
    };
    assert_eq!(subagents, ["a1"]);
    assert_eq!(
        next(&mut notices).await.1.event,
        HookEvent::SubagentFinished
    );
}

#[tokio::test]
async fn takes_the_report_of_a_session_that_another_one_started() {
    let (server, _reports, mut calls) = HookServer::start().await.unwrap();
    let access = ToolAccess {
        is_child: true,
        ..ToolAccess::default()
    };
    let to = server.open(SessionId::generate(), Some(access));
    let arguments = json!({ "outcome": "succeeded", "report": "All done." });
    let params = json!({ "name": "report_done", "arguments": arguments });
    let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params });
    let answering = tokio::spawn(async move {
        let request = calls.recv().await.unwrap();
        request.reply.send(Ok("ok".into())).unwrap();
        request.call
    });
    let url = to.tools_url.unwrap();
    let (_, answer) = send(&url, &to.token, &call.to_string()).await;
    assert!(answer.contains("\"isError\":false"), "{answer}");
    let expected = ToolCall::ReportDone {
        outcome: Outcome::Succeeded,
        report: "All done.".into(),
    };
    assert_eq!(answering.await.unwrap(), expected);
}

#[tokio::test]
async fn reminds_a_session_of_its_report_once() {
    let (server, mut reports, _calls) = HookServer::start().await.unwrap();
    let access = ToolAccess {
        is_child: true,
        ..ToolAccess::default()
    };
    let reminder = access.reminder.clone();
    let to = server.open(SessionId::generate(), Some(access));
    let blocks = async |tasks: Value| {
        let stop = body("Stop", json!({ "background_tasks": tasks }));
        let (status, answer) = send(&to.url, &to.token, &stop).await;
        assert_eq!(status, 200);
        answer.contains("\"decision\":\"block\"")
    };
    reminder.set(true);
    // It goes on by itself when that ends.
    assert!(!blocks(json!([{ "status": "running", "command": "npm test" }])).await);
    next(&mut reports).await;
    assert!(blocks(json!([])).await);
    assert!(reports.try_recv().is_err());
    assert!(!blocks(json!([])).await);
    next(&mut reports).await;
}

#[tokio::test]
async fn rejects_notices_without_the_token_of_the_session() {
    let (server, mut notices, _calls) = HookServer::start().await.unwrap();
    let (first, second) = (SessionId::generate(), SessionId::generate());
    let (to_first, to_second) = (server.open(first, None), server.open(second, None));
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
    let (server, mut reports, _calls) = HookServer::start().await.unwrap();
    let id = SessionId::generate();
    let to = server.open(id, None);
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

    let (server, mut reports, _calls) = HookServer::start().await.unwrap();
    let to = server.open(SessionId::generate(), None);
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

#[tokio::test]
async fn takes_calls_only_from_sessions_with_tools() {
    let (server, _reports, mut calls) = HookServer::start().await.unwrap();
    let (parent, child) = (SessionId::generate(), SessionId::generate());
    let access = ToolAccess {
        starts_others: true,
        ..ToolAccess::default()
    };
    let to = server.open(parent, Some(access));
    let url = to.tools_url.clone().unwrap();
    let to_child = server.open(child, None);
    assert_eq!(to_child.tools_url, None);

    let call = |name: &str, arguments: Value| {
        let params = json!({ "name": name, "arguments": arguments });
        json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": params }).to_string()
    };
    let read = call("read_session", json!({ "session_id": child }));
    assert_eq!(post(&url, &to_child.token, &read).await, 401);
    let childs_url = format!("{}/tools", to_child.url);
    assert_eq!(post(&childs_url, &to_child.token, &read).await, 401);

    let answering = tokio::spawn(async move {
        let request = calls.recv().await.unwrap();
        assert_eq!(request.caller, parent);
        assert_eq!(request.call, ToolCall::ReadSession { session_id: child });
        request.reply.send(Err("no".into())).unwrap();
        calls
    });
    let (status, answer) = send(&url, &to.token, &read).await;
    let answer: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!((status, &answer["id"]), (200, &json!(7)));
    let content = json!([{ "type": "text", "text": "no" }]);
    assert_eq!(
        answer["result"],
        json!({ "content": content, "isError": true })
    );

    // What is wrong with the arguments goes to the agent, and the call no further.
    let mut calls = answering.await.unwrap();
    let wrong = call("read_session", json!({ "session_id": "first" }));
    let (_, answer) = send(&url, &to.token, &wrong).await;
    assert!(answer.contains("\"isError\":true"), "{answer}");
    assert!(calls.try_recv().is_err());
}

#[tokio::test]
async fn asks_the_user_before_a_tool_that_changes_something() {
    let (server, mut reports, _calls) = HookServer::start().await.unwrap();
    let to = server.open(SessionId::generate(), Some(ToolAccess::default()));
    for (tool, asks) in [
        ("mcp__boughs__create_session", true),
        ("mcp__boughs__list_sessions", false),
        ("mcp__boughs__report_done", false),
        ("Bash", false),
    ] {
        let notice = body("PreToolUse", json!({ "tool_name": tool }));
        let (status, answer) = send(&to.url, &to.token, &notice).await;
        assert_eq!(status, 200);
        assert_eq!(
            answer.contains("\"permissionDecision\":\"ask\""),
            asks,
            "{tool}"
        );
        next(&mut reports).await;
    }
}

#[tokio::test]
async fn sends_the_work_of_a_subagent_to_a_session() {
    let (server, mut reports, _calls) = HookServer::start().await.unwrap();
    let access = |starts_others| ToolAccess {
        starts_others,
        ..ToolAccess::default()
    };
    let to = server.open(SessionId::generate(), Some(access(true)));
    let start = |kind: &str| {
        let input = json!({ "subagent_type": kind, "prompt": "Fix it" });
        body(
            "PreToolUse",
            json!({ "tool_name": "Agent", "tool_input": input }),
        )
    };
    let denied = "\"permissionDecision\":\"deny\"";
    let (_, answer) = send(&to.url, &to.token, &start("general-purpose")).await;
    assert!(answer.contains(denied) && answer.contains("create_session"));
    // It never ran, so the first notice is the one of the next.
    let (_, answer) = send(&to.url, &to.token, &start("Explore")).await;
    assert!(!answer.contains(denied), "{answer}");
    let HookEvent::ToolStarted(tool) = next(&mut reports).await.1.event else {
        panic!();
    };
    assert_eq!(tool.input["subagent_type"], "Explore");

    // Without the tools, there is nothing else to use.
    let other = server.open(SessionId::generate(), Some(access(false)));
    let (_, answer) = send(&other.url, &other.token, &start("general-purpose")).await;
    assert!(!answer.contains(denied), "{answer}");
}

#[tokio::test]
async fn denies_what_a_session_asks_until_the_user_answers() {
    let (server, mut reports, _calls) = HookServer::start().await.unwrap();
    let access = ToolAccess {
        is_child: true,
        ..ToolAccess::default()
    };
    let id = SessionId::generate();
    let to = server.open(id, Some(access));
    let ask = |command: &str| {
        let input = json!({ "command": command });
        let request = body(
            "PermissionRequest",
            json!({ "tool_name": "Bash", "tool_input": input }),
        );
        let (url, token) = (to.url.clone(), to.token.clone());
        tokio::spawn(async move { send(&url, &token, &request).await })
    };
    let mut asked = async || match next(&mut reports).await.1.event {
        HookEvent::PermissionRequested(tool) => tool,
        event => panic!("{event:?}"),
    };

    let answer = ask("rm a");
    let tool = asked().await;
    assert!(server.deny(id, &tool, "Keep it.".into()));
    assert!(!server.deny(id, &tool, "Keep it.".into()));
    let (status, answer) = answer.await.unwrap();
    assert_eq!(status, 200);
    let answer: Value = serde_json::from_str(&answer).unwrap();
    let decision = json!({ "behavior": "deny", "message": "Keep it." });
    assert_eq!(answer["hookSpecificOutput"]["decision"], decision);

    // Claude Code closes the connection when the user answers.
    let answered = ask("rm b");
    let tool = asked().await;
    answered.abort();
    let is_gone = async {
        while server.deny(id, &tool, String::new()) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::sleep(Duration::from_millis(200)).await;
    timeout(Duration::from_secs(5), is_gone).await.unwrap();
}
