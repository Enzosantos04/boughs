#![cfg(windows)]

use std::time::Duration;

use boughs_lib::{
    domain::{event::SessionEvent, session::TerminalSize},
    infra::{
        pty,
        session_actor::{self, SessionHandle},
    },
};
use portable_pty::CommandBuilder;
use tokio::{sync::mpsc::Receiver, time::timeout};

const LIMIT: Duration = Duration::from_secs(20);
/// What Windows asks when it opens, and what the interface answers. The console
/// that comes with Boughs also asks which terminal this is.
const QUESTIONS: [(&str, &[u8]); 2] = [("\x1b[6n", b"\x1b[1;1R"), ("\x1b[c", b"\x1b[?1;2c")];

struct Terminal {
    handle: SessionHandle,
    events: Receiver<SessionEvent>,
    text: String,
}

impl Terminal {
    fn open(script: &str) -> Self {
        let (handle, events) = session_actor::spawn(cmd(script));
        let text = String::new();
        Self {
            handle,
            events,
            text,
        }
    }

    /// Adds to the text and answers the questions in it.
    fn receive(&mut self, bytes: &[u8]) {
        let before = QUESTIONS.map(|(question, _)| self.text.matches(question).count());
        self.text.push_str(&String::from_utf8_lossy(bytes));
        for ((question, answer), before) in QUESTIONS.into_iter().zip(before) {
            for _ in before..self.text.matches(question).count() {
                // The process may have ended.
                let _ = self.handle.write(answer.to_vec());
            }
        }
    }

    async fn read_until(&mut self, expected: &str) {
        let found = timeout(LIMIT, async {
            while !self.text.contains(expected) {
                match self.events.recv().await {
                    Some(SessionEvent::Output(bytes)) => self.receive(&bytes),
                    Some(SessionEvent::Exited { .. }) => {}
                    None => return false,
                }
            }
            true
        })
        .await;
        assert_eq!(found, Ok(true), "no {expected:?} in {:?}", self.text);
    }

    /// Everything until the end. The exit may be reported before the last output.
    async fn read_to_end(mut self) -> (String, Option<u32>) {
        let mut exit = None;
        timeout(LIMIT, async {
            while let Some(event) = self.events.recv().await {
                match event {
                    SessionEvent::Output(bytes) => self.receive(&bytes),
                    SessionEvent::Exited { code } => exit = Some(code),
                }
            }
        })
        .await
        .expect("timed out");
        (self.text, exit.expect("ended without reporting the exit"))
    }
}

fn cmd(script: &str) -> pty::PtyProcess {
    let mut command = CommandBuilder::new("cmd.exe");
    // With `/v:on`, `!line!` is read when it is used.
    command.args(["/d", "/v:on", "/c", script]);
    pty::open(command, TerminalSize { cols: 80, rows: 24 }).unwrap()
}

#[tokio::test]
async fn reads_writes_and_reports_exit() {
    let mut terminal = Terminal::open("echo ready& set /p line=& echo got:!line!& exit 7");
    terminal.read_until("ready").await;
    terminal.handle.write(b"hello\r".to_vec()).unwrap();
    let (text, code) = terminal.read_to_end().await;
    assert!(text.contains("got:hello"), "{text:?}");
    assert_eq!(code, Some(7));
}

#[tokio::test]
async fn stops_the_process() {
    let mut terminal = Terminal::open("echo ready& ping -n 60 127.0.0.1 > nul");
    terminal.read_until("ready").await;
    terminal.handle.stop().unwrap();
    terminal.read_to_end().await;
}

/// The console of Windows drops them. Cargo puts the folder of the app in the
/// PATH, so the tests find the one that comes with Boughs.
#[cfg(target_arch = "x86_64")]
#[tokio::test]
async fn images_arrive_whole() {
    const IMAGE: &str = "\x1b_Ga=T,U=1,q=2,f=24,s=1,v=1,i=7;AAAA\x1b\\";
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(&file, format!("before{IMAGE}after")).unwrap();
    let mut terminal = Terminal::open(&format!("type {}", file.path().display()));
    terminal.read_until(&format!("before{IMAGE}after")).await;
    terminal.read_to_end().await;
}
