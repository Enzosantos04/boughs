//! Localiza os executáveis externos. Todas as funções bloqueiam.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::error::AppError;

/// Primeira versão com o hook `Interrupt`.
const MIN_CLAUDE: [u32; 3] = [2, 1, 335];

#[derive(Debug, Clone)]
pub struct ClaudeExecutable {
    pub program: PathBuf,
    /// PATH repassado ao Claude, para ele achar git, node e afins.
    pub search_path: OsString,
}

pub fn find_claude() -> Result<ClaudeExecutable, AppError> {
    let search_path = search_path();
    let program = which::which_in("claude", Some(&search_path), "/")
        .map_err(|_| AppError::ExecutableNotFound("claude"))?;
    check_version(&program, &search_path)?;
    Ok(ClaudeExecutable {
        program,
        search_path,
    })
}

fn check_version(program: &Path, search_path: &OsString) -> Result<(), AppError> {
    let mut command = Command::new(program);
    command
        .arg("--version")
        .env("PATH", search_path)
        .stdin(Stdio::null());
    hide_console(&mut command);
    let output = command
        .output()
        .map_err(|error| AppError::ClaudeVersion(error.to_string()))?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let version = parse_version(&text).ok_or(AppError::ClaudeVersion(text))?;
    if version < MIN_CLAUDE {
        return Err(AppError::ClaudeOutdated {
            found: format_version(version),
            minimum: format_version(MIN_CLAUDE),
        });
    }
    Ok(())
}

/// Lê o começo de "2.1.358 (Claude Code)".
fn parse_version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.split_whitespace().next()?.split('.');
    let mut next = || parts.next()?.parse().ok();
    Some([next()?, next()?, next()?])
}

fn format_version(version: [u32; 3]) -> String {
    version.map(|part| part.to_string()).join(".")
}

/// Junta o PATH do shell do usuário, o do processo e as pastas de instalação comuns.
fn search_path() -> OsString {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let sources = [shell_path(), std::env::var_os("PATH")];
    let found = sources
        .iter()
        .flatten()
        .flat_map(std::env::split_paths)
        .chain(common_dirs());
    for dir in found {
        if dir.is_absolute() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    std::env::join_paths(dirs).unwrap_or_default()
}

fn common_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = std::env::home_dir() {
        dirs.push(home.join(".local").join("bin"));
    }
    if cfg!(unix) {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    dirs
}

/// Um app aberto pelo Finder ou por um menu do Linux não herda o PATH do shell.
#[cfg(unix)]
fn shell_path() -> Option<OsString> {
    use std::{
        io::Read,
        os::unix::{ffi::OsStringExt, process::CommandExt},
        sync::mpsc,
        thread,
        time::Duration,
    };

    const START: &[u8] = b"__BOUGHS_PATH_START__";
    const END: &[u8] = b"__BOUGHS_PATH_END__";

    let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
    let mut command = Command::new(shell);
    command
        .args([
            "-ilc",
            "printf __BOUGHS_PATH_START__; printenv PATH; printf __BOUGHS_PATH_END__",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // SAFETY: `setsid` pode ser chamada entre fork e exec. Ela impede que o
    // shell interativo tome o terminal de onde o app foi aberto.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }

    let mut child = command.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut output = Vec::new();
        let _ = stdout.read_to_end(&mut output);
        let _ = sender.send(output);
    });
    // Um shell com inicialização travada não pode travar o app.
    let output = receiver.recv_timeout(Duration::from_secs(5)).ok();
    if output.is_none() {
        let _ = child.kill();
    }
    let _ = child.wait();

    let output = output?;
    let start = find(&output, START)? + START.len();
    let length = find(&output[start..], END)?;
    let path = output[start..start + length].trim_ascii();
    (!path.is_empty()).then(|| OsString::from_vec(path.to_vec()))
}

#[cfg(unix)]
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(not(unix))]
fn shell_path() -> Option<OsString> {
    None
}

#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut Command) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_claude_version() {
        assert_eq!(parse_version("2.1.358 (Claude Code)"), Some([2, 1, 358]));
        assert_eq!(parse_version("erro"), None);
        assert_eq!(parse_version(""), None);
    }

    #[test]
    fn compares_versions_by_number() {
        assert!(parse_version("2.1.99").unwrap() < MIN_CLAUDE);
        assert!(parse_version("2.10.0").unwrap() > MIN_CLAUDE);
    }

    #[cfg(unix)]
    #[test]
    fn reads_path_from_shell() {
        let path = shell_path().expect("o shell deveria informar o PATH");
        assert!(std::env::split_paths(&path).any(|dir| dir == Path::new("/usr/bin")));
    }
}
