use std::{
    env,
    io::{Read, Write},
};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

use crate::{domain::session::TerminalSize, error::AppError};

pub struct PtyProcess {
    pub master: Box<dyn MasterPty + Send>,
    pub reader: Box<dyn Read + Send>,
    pub writer: Box<dyn Write + Send>,
    pub child: Box<dyn Child + Send + Sync>,
}

pub fn open(command: CommandBuilder, size: TerminalSize) -> Result<PtyProcess, AppError> {
    let pair = native_pty_system()
        .openpty(size.into())
        .map_err(pty_error)?;
    let reader = pair.master.try_clone_reader().map_err(pty_error)?;
    let writer = pair.master.take_writer().map_err(pty_error)?;
    let child = pair.slave.spawn_command(command).map_err(pty_error)?;

    Ok(PtyProcess {
        master: pair.master,
        reader,
        writer,
        child,
    })
}

impl From<TerminalSize> for PtySize {
    fn from(size: TerminalSize) -> Self {
        PtySize {
            cols: size.cols,
            rows: size.rows,
            pixel_width: 0,
            pixel_height: 0,
        }
    }
}

/// Whether images arrive at the interface. The console of Windows drops them, but
/// the one that comes next to the app does not, and `portable-pty` prefers it.
pub fn passes_images() -> bool {
    if cfg!(not(windows)) {
        return true;
    }
    let files = ["conpty.dll", "OpenConsole.exe"];
    // They are only for this architecture.
    cfg!(target_arch = "x86_64")
        && env::current_exe()
            .is_ok_and(|app| files.iter().all(|file| app.with_file_name(file).is_file()))
}

fn pty_error(error: impl std::fmt::Display) -> AppError {
    AppError::Pty(error.to_string())
}
