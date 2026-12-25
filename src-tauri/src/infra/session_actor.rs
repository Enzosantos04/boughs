//! Uma task por sessão, única dona do processo. Leitura, escrita e espera do
//! processo são bloqueantes, então cada uma roda em uma thread própria.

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
/// Limita a saída em memória: com a fila cheia, a leitura do PTY espera.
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

/// Precisa ser chamada dentro de um runtime tokio.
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
            // A saída vem primeiro, para não mandar sinal a um processo que já terminou.
            biased;
            code = &mut exit => break code.ok().flatten(),
            command = commands.recv(), if commands_open => match command {
                Some(SessionCommand::Write(data)) => {
                    let _ = input.send(data);
                }
                Some(SessionCommand::Resize(size)) => resize(master.as_ref(), size),
                // Sem nenhum handle ninguém mais controla o processo, então ele também encerra.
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
    // Falha aqui só deixa o terminal com o tamanho antigo.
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

/// No Unix, `kill` só manda SIGHUP, que o processo pode ignorar.
#[cfg(unix)]
fn force_kill(pid: Option<u32>) {
    if let Some(pid) = pid.and_then(|pid| i32::try_from(pid).ok()) {
        // SAFETY: `kill` só recebe inteiros e não acessa memória nossa.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
}

/// No Windows, `kill` já é o TerminateProcess.
#[cfg(not(unix))]
fn force_kill(_pid: Option<u32>) {}
