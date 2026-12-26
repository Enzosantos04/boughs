//! Locates external executables. Every function here blocks.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::error::AppError;

/// First version with the `Interrupt` hook.
const MIN_CLAUDE: [u32; 3] = [2, 1, 335];
/// Where npm puts the program, next to the script that opens it.
const NPM_CLAUDE: &str = "node_modules/@anthropic-ai/claude-code/bin/claude.exe";

#[derive(Debug, Clone)]
pub struct ClaudeExecutable {
    pub program: PathBuf,
    pub version: String,
    /// PATH handed to Claude, so it can find git, node and the like.
    pub search_path: OsString,
}

#[derive(Debug, Clone)]
pub struct CodexExecutable {
    pub program: PathBuf,
    /// PATH handed to Codex, which may need node.
    pub search_path: OsString,
}

pub fn find_codex() -> Result<CodexExecutable, AppError> {
    let (program, search_path) = locate("codex")?;
    Ok(CodexExecutable {
        program,
        search_path,
    })
}

pub fn find_claude() -> Result<ClaudeExecutable, AppError> {
    let (program, search_path) = locate_claude()?;
    let version = check_version(&program, &search_path)?;
    Ok(ClaudeExecutable {
        program,
        version,
        search_path,
    })
}

/// Even if it is too old. Also returns the PATH it was found in.
pub fn locate_claude() -> Result<(PathBuf, OsString), AppError> {
    let (program, search_path) = locate("claude")?;
    Ok((behind_script(program)?, search_path))
}

/// Returns the program and the PATH it was found in.
pub fn locate(name: &'static str) -> Result<(PathBuf, OsString), AppError> {
    let search_path = search_path();
    let program = which::which_in(name, Some(&search_path), "/")
        .map_err(|_| AppError::ExecutableNotFound(name))?;
    Ok((program, search_path))
}

/// On Windows, npm adds a script to the PATH. It would run in `cmd`, which takes
/// some characters of the prompt as commands, so it is never used.
fn behind_script(program: PathBuf) -> Result<PathBuf, AppError> {
    let is_script = program.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("cmd") || extension.eq_ignore_ascii_case("bat")
    });
    if !is_script {
        return Ok(program);
    }
    let program = program.with_file_name(NPM_CLAUDE);
    if program.is_file() {
        Ok(program)
    } else {
        Err(AppError::ExecutableNotFound("claude"))
    }
}

/// Returns the version, if it is new enough.
fn check_version(program: &Path, search_path: &OsString) -> Result<String, AppError> {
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
    Ok(format_version(version))
}

/// Parses the start of "2.1.358 (Claude Code)".
fn parse_version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.split_whitespace().next()?.split('.');
    let mut next = || parts.next()?.parse().ok();
    Some([next()?, next()?, next()?])
}

fn format_version(version: [u32; 3]) -> String {
    version.map(|part| part.to_string()).join(".")
}

/// Merges the user's shell PATH, the process PATH and common install folders.
pub fn search_path() -> OsString {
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

/// An app opened from Finder or a Linux menu does not inherit the shell PATH.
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
    // SAFETY: `setsid` may be called between fork and exec. It keeps the
    // interactive shell from taking over the terminal the app was opened from.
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
    // A shell that hangs on startup must not hang the app.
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
pub fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn hide_console(_command: &mut Command) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_claude_version() {
        assert_eq!(parse_version("2.1.358 (Claude Code)"), Some([2, 1, 358]));
        assert_eq!(parse_version("error"), None);
        assert_eq!(parse_version(""), None);
    }

    #[test]
    fn compares_versions_by_number() {
        assert!(parse_version("2.1.99").unwrap() < MIN_CLAUDE);
        assert!(parse_version("2.10.0").unwrap() > MIN_CLAUDE);
    }

    #[test]
    fn skips_the_script_of_npm() {
        let dir = tempfile::TempDir::new().unwrap();
        let script = dir.path().join("claude.CMD");
        assert!(matches!(
            behind_script(script.clone()),
            Err(AppError::ExecutableNotFound("claude"))
        ));

        let program = dir.path().join(NPM_CLAUDE);
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "").unwrap();
        assert_eq!(behind_script(script).unwrap(), program);
        assert_eq!(behind_script(program.clone()).unwrap(), program);
    }

    #[cfg(unix)]
    #[test]
    fn reads_path_from_shell() {
        let path = shell_path().expect("the shell should report PATH");
        assert!(std::env::split_paths(&path).any(|dir| dir == Path::new("/usr/bin")));
    }
}
