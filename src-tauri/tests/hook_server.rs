use std::time::Duration;

use boughs_lib::{
    domain::{
        hook::{HookEvent, HookNotice},
        session::SessionId,
    },
    infra::hook_server::HookServer,
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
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

async fn next(notices: &mut Receiver<(SessionId, HookNotice)>) -> (SessionId, HookNotice) {
    timeout(Duration::from_secs(5), notices.recv())
        .await
        .expect("timed out")
        .unwrap()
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
