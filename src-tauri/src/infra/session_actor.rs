//! One task per session, the sole owner of its process. Reading, writing and
//! waiting on the process all block, so each runs on its own thread.

use std::{
    io::{Read, Write},
    sync::mpsc as std_mpsc,
    thread,
    time::Duration,
};

use portable_pty::MasterPty;
use tokio::{
    sync::{mpsc, oneshot},
    time::{Instant, sleep_until},
};

use crate::{
    domain::{event::SessionEvent, session::TerminalSize},
    error::AppError,
    infra::pty::PtyProcess,
};

const READ_BUFFER: usize = 16 * 1024;
/// Bounds the output held in memory: when the queue is full, PTY reads wait.
const EVENT_QUEUE: usize = 256;
const KILL_GRACE: Duration = Duration::from_secs(3);

enum SessionCommand {
    Write(Vec<u8>),
    Resize(TerminalSize),
    Stop,
}

#[derive(Clone)]
pub struct SessionHandle {
    commands: mpsc::UnboundedSender<SessionCommand>,
}

impl SessionHandle {
    /// Of no process.
    #[cfg(test)]
    pub fn detached() -> Self {
        Self {
            commands: mpsc::unbounded_channel().0,
        }
    }

    pub fn write(&self, data: Vec<u8>) -> Result<(), AppError> {
        self.send(SessionCommand::Write(data))
    }

    pub fn resize(&self, size: TerminalSize) -> Result<(), AppError> {
        self.send(SessionCommand::Resize(size))
    }

    pub fn stop(&self) -> Result<(), AppError> {
        self.send(SessionCommand::Stop)
    }

    fn send(&self, command: SessionCommand) -> Result<(), AppError> {
        self.commands
            .send(command)
            .map_err(|_| AppError::SessionClosed)
    }
}

/// Must be called from within a tokio runtime.
pub fn spawn(process: PtyProcess) -> (SessionHandle, mpsc::Receiver<SessionEvent>) {
    let (commands_tx, commands_rx) = mpsc::unbounded_channel();
    let (events_tx, events_rx) = mpsc::channel(EVENT_QUEUE);
    tokio::spawn(run(process, commands_rx, events_tx));
    (
        SessionHandle {
            commands: commands_tx,
        },
        events_rx,
    )
}

async fn run(
    process: PtyProcess,
    mut commands: mpsc::UnboundedReceiver<SessionCommand>,
    events: mpsc::Sender<SessionEvent>,
) {
    let PtyProcess {
        master,
        reader,
        writer,
        mut child,
    } = process;
    let mut killer = child.clone_killer();
    let pid = child.process_id();
    let input = spawn_writer(writer);
    spawn_reader(reader, events.clone());

    let (exit_tx, mut exit) = oneshot::channel();
    thread::spawn(move || {
        let code = child.wait().ok().map(|status| status.exit_code());
        let _ = exit_tx.send(code);
    });

    let mut kill_deadline: Option<Instant> = None;
    let mut commands_open = true;
    let code = loop {
        tokio::select! {
            // Exit is checked first, to avoid signaling a process that is already gone.
            biased;
            code = &mut exit => break code.ok().flatten(),
            command = commands.recv(), if commands_open => match command {
                Some(SessionCommand::Write(data)) => {
                    let _ = input.send(data);
                }
                Some(SessionCommand::Resize(size)) => resize(master.as_ref(), size),
                // With no handles left nobody controls the process, so it is stopped too.
                stop_or_closed => {
                    commands_open = stop_or_closed.is_some();
                    if kill_deadline.is_none() {
                        let _ = killer.kill();
                        kill_deadline = Some(Instant::now() + KILL_GRACE);
                    }
                }
            },
            _ = sleep_until(kill_deadline.unwrap_or_else(Instant::now)), if kill_deadline.is_some() => {
                force_kill(pid);
                kill_deadline = Some(Instant::now() + KILL_GRACE);
            }
        }
    };

    let _ = events.send(SessionEvent::Exited { code }).await;
}

fn resize(master: &dyn MasterPty, size: TerminalSize) {
    // A failure here only leaves the terminal at its old size.
    let _ = master.resize(size.into());
}

fn spawn_reader(mut reader: Box<dyn Read + Send>, events: mpsc::Sender<SessionEvent>) {
    thread::spawn(move || {
        let mut buffer = vec![0; READ_BUFFER];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => {
                    let output = SessionEvent::Output(buffer[..read].to_vec());
                    if events.blocking_send(output).is_err() {
                        break;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
    });
}

fn spawn_writer(mut writer: Box<dyn Write + Send>) -> std_mpsc::Sender<Vec<u8>> {
    let (input, pending) = std_mpsc::channel::<Vec<u8>>();
    thread::spawn(move || {
        for data in pending {
            if writer
                .write_all(&data)
                .and_then(|()| writer.flush())
                .is_err()
            {
                break;
            }
        }
    });
    input
}

/// On Unix, `kill` only sends SIGHUP, which the process may ignore.
#[cfg(unix)]
fn force_kill(pid: Option<u32>) {
    if let Some(pid) = pid.and_then(|pid| i32::try_from(pid).ok()) {
        // SAFETY: `kill` only takes integers and does not touch our memory.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
}

/// On Windows, `kill` is already TerminateProcess.
#[cfg(not(unix))]
fn force_kill(_pid: Option<u32>) {}
