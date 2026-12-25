use std::io::{Read, Write};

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

fn pty_error(error: impl std::fmt::Display) -> AppError {
    AppError::Pty(error.to_string())
}
