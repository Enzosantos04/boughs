//! Claude Code only tells how much of the plan was used to its status line, a
//! command that gets the data as input and prints what to show. This one sends
//! a copy to Boughs and hands the data over to the status line of the user.

use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    path::Path,
    time::Duration,
};

use serde_json::{Value, json};

/// First argument of the app when it runs as a status line.
pub const ARGUMENT: &str = "status-line";
/// Last argument when there is no status line to hand the data over to.
pub const QUIET: &str = "quiet";
const TIMEOUT: Duration = Duration::from_secs(1);

/// The setting for a session in `folder`. `None` leaves the status line alone.
/// Blocks.
pub fn setting(config: Option<&Path>, folder: &Path, url: &str) -> Option<Value> {
    let app = env::current_exe().ok()?;
    let app = if cfg!(windows) {
        // Git Bash and PowerShell do not agree on how to run a path in quotes,
        // so it is found in the PATH.
        app.file_stem()?.to_str()?.to_string()
    } else {
        quote(app.to_str()?)
    };
    let send = format!("{app} {ARGUMENT} {}", quote(url));
    let Some(mut setting) = users_setting(config, folder) else {
        let command = format!("{send} {QUIET}");
        return Some(json!({ "type": "command", "command": command }));
    };
    let command = setting["command"].as_str()?;
    let command = if cfg!(windows) {
        pipe_in_any_shell(&send, command)?
    } else {
        // The line break keeps a comment at the end from hiding the brace.
        format!("{send} | {{ {command}\n}}")
    };
    setting["command"] = command.into();
    Some(setting)
}

/// On Windows, Claude Code uses Git Bash or, without it, PowerShell. A pipe is the
/// same in both, but not what groups several commands: those are left alone.
fn pipe_in_any_shell(send: &str, command: &str) -> Option<String> {
    let is_single = !command.contains([';', '&', '\n']);
    is_single.then(|| format!("{send} | {command}"))
}

/// The PATH for Claude Code, where the status line finds the app on Windows.
pub fn search_path(path: &OsStr) -> OsString {
    let app = env::current_exe().ok().filter(|_| cfg!(windows));
    let Some(folder) = app.as_deref().and_then(Path::parent) else {
        return path.to_os_string();
    };
    // At the end, so that it hides nothing of the user.
    let folders = env::split_paths(path).chain([folder.to_path_buf()]);
    env::join_paths(folders).unwrap_or_else(|_| path.to_os_string())
}

/// The one Claude Code would use. The first file that sets it wins.
fn users_setting(config: Option<&Path>, folder: &Path) -> Option<Value> {
    let project = folder.join(".claude");
    let files = [
        Some(project.join("settings.local.json")),
        Some(project.join("settings.json")),
        config.map(|config| config.join("settings.json")),
    ];
    files.into_iter().flatten().find_map(|file| {
        let mut settings: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        let setting = settings.get_mut("statusLine")?.take();
        (!setting.is_null()).then_some(setting)
    })
}

/// For the shell. PowerShell reads it the same way, if there is no `'` in it.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// What the app does when it runs as a status line. Nothing here may fail out
/// loud, because it would break the status line of the user.
pub fn forward(url: &str, token: &str, quiet: bool) {
    let mut status = Vec::new();
    let _ = io::stdin().read_to_end(&mut status);
    if !quiet {
        let mut stdout = io::stdout();
        let _ = stdout.write_all(&status).and_then(|()| stdout.flush());
    }
    let _ = send(url, token, &status);
}

fn send(url: &str, token: &str, status: &[u8]) -> io::Result<()> {
    let (address, path) = url
        .strip_prefix("http://")
        .and_then(|url| url.split_once('/'))
        .ok_or(io::ErrorKind::InvalidInput)?;
    let address: SocketAddr = address
        .parse()
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let mut stream = TcpStream::connect_timeout(&address, TIMEOUT)?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    write!(
        stream,
        "POST /{path} HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status.len()
    )?;
    stream.write_all(status)?;
    // Waits for the answer, so the connection does not close halfway.
    stream.read_to_end(&mut Vec::new())?;
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use std::process::Command;

    use super::*;

    const URL: &str = "http://127.0.0.1:1/sessions/1/status";

    fn write(folder: &Path, name: &str, command: &str) {
        fs::create_dir_all(folder).unwrap();
        let setting = json!({ "type": "command", "command": command, "padding": 2 });
        let settings = json!({ "statusLine": setting }).to_string();
        fs::write(folder.join(name), settings).unwrap();
    }

    fn command(setting: Option<Value>) -> String {
        setting.unwrap()["command"].as_str().unwrap().to_string()
    }

    #[test]
    fn keeps_the_status_line_of_the_user() {
        let (config, folder) = (
            tempfile::TempDir::new().unwrap(),
            tempfile::TempDir::new().unwrap(),
        );
        let project = folder.path().join(".claude");
        let read = || setting(Some(config.path()), folder.path(), URL);

        let alone = read();
        assert!(command(alone).ends_with("/status' quiet"));

        write(config.path(), "settings.json", "user");
        assert_eq!(read().unwrap()["padding"], 2);
        assert!(command(read()).ends_with("| { user\n}"));

        // The same order as in Claude Code.
        write(&project, "settings.json", "project");
        assert!(command(read()).ends_with("| { project\n}"));
        write(&project, "settings.local.json", "local");
        assert!(command(read()).ends_with("| { local\n}"));

        // Without knowing what it is, it is better not to touch it.
        let unknown = json!({ "statusLine": { "type": "other" } }).to_string();
        fs::write(project.join("settings.local.json"), unknown).unwrap();
        assert_eq!(read(), None);
    }

    #[test]
    fn leaves_alone_what_depends_on_the_shell() {
        let pipe = |command| pipe_in_any_shell("send", command);
        let script = "powershell -NoProfile -File C:/line.ps1";
        assert_eq!(pipe(script).unwrap(), format!("send | {script}"));
        assert_eq!(pipe("input=$(cat); echo $input"), None);
        assert_eq!(pipe("& 'C:/my line.exe'"), None);
    }

    #[test]
    fn makes_a_command_the_shell_understands() {
        let config = tempfile::TempDir::new().unwrap();
        write(config.path(), "settings.json", "echo \"it's\"; cat # end");
        let command = command(setting(Some(config.path()), config.path(), URL));
        // In place of the app, which is not what runs the tests.
        let (_, users) = command.split_once(" | ").unwrap();
        let shell = format!("echo data | {users}");
        let output = Command::new("sh").args(["-c", &shell]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "it's\ndata\n");

        assert_eq!(quote("/it's here"), r"'/it'\''s here'");
    }
}
