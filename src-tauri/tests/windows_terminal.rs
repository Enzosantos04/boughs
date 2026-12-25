#![cfg(windows)]

use std::time::Duration;

use boughs_lib::{
    domain::{event::SessionEvent, session::TerminalSize},
    infra::{pty, session_actor},
};
use portable_pty::CommandBuilder;
use tokio::{sync::mpsc::Receiver, time::timeout};

const LIMIT: Duration = Duration::from_secs(20);
/// Windows asks where the cursor is, and the interface answers.
const CURSOR_QUESTION: &str = "\x1b[6n";
const CURSOR_ANSWER: &[u8] = b"\x1b[1;1R";

fn cmd(script: &str) -> pty::PtyProcess {
    let mut command = CommandBuilder::new("cmd.exe");
    // With `/v:on`, `!line!` is read when it is used.
    command.args(["/d", "/v:on", "/c", script]);
    pty::open(command, TerminalSize { cols: 80, rows: 24 }).unwrap()
}

async fn read_until(events: &mut Receiver<SessionEvent>, expected: &str) {
    let mut text = String::new();
    let found = timeout(LIMIT, async {
        while !text.contains(expected) {
            match events.recv().await {
                Some(SessionEvent::Output(bytes)) => {
                    text.push_str(&String::from_utf8_lossy(&bytes));
                }
                Some(SessionEvent::Exited { .. }) => {}
                None => return false,
            }
        }
        true
    })
    .await;
    assert_eq!(found, Ok(true), "no {expected:?} in {text:?}");
}

/// Everything until the end. The exit may be reported before the last output.
async fn read_to_end(events: &mut Receiver<SessionEvent>) -> (String, Option<u32>) {
    let (mut text, mut exit) = (String::new(), None);
    timeout(LIMIT, async {
        while let Some(event) = events.recv().await {
            match event {
                SessionEvent::Output(bytes) => text.push_str(&String::from_utf8_lossy(&bytes)),
                SessionEvent::Exited { code } => exit = Some(code),
            }
        }
    })
    .await
    .expect("timed out");
    (text, exit.expect("ended without reporting the exit"))
}

#[tokio::test]
async fn reads_writes_and_reports_exit() {
    let (handle, mut events) =
        session_actor::spawn(cmd("echo ready& set /p line=& echo got:!line!& exit 7"));
    read_until(&mut events, CURSOR_QUESTION).await;
    handle.write(CURSOR_ANSWER.to_vec()).unwrap();
    read_until(&mut events, "ready").await;
    handle.write(b"hello\r".to_vec()).unwrap();
    let (text, code) = read_to_end(&mut events).await;
    assert!(text.contains("got:hello"), "{text:?}");
    assert_eq!(code, Some(7));
}

#[tokio::test]
async fn stops_the_process() {
    let (handle, mut events) = session_actor::spawn(cmd("echo ready& ping -n 60 127.0.0.1 > nul"));
    read_until(&mut events, CURSOR_QUESTION).await;
    handle.write(CURSOR_ANSWER.to_vec()).unwrap();
    read_until(&mut events, "ready").await;
    handle.stop().unwrap();
    read_to_end(&mut events).await;
}
