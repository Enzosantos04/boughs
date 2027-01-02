use std::{
    env,
    fs::{self, File},
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

use chrono::{DateTime, Utc};
use portable_pty::CommandBuilder;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    domain::{
        orchestration::{FREE_TOOLS, permission_reason},
        session::Session,
    },
    error::AppError,
    infra::{
        executables::{ClaudeExecutable, hide_console},
        hook_server::HookEndpoint,
        mcp, pty, status_line,
    },
};

/// The token goes in the environment because other users can see command lines.
pub const TOKEN_VAR: &str = "BOUGHS_HOOK_TOKEN";
/// Claude Code only draws images in the terminals it knows, unless this is set.
const IMAGES_VAR: &str = "CLAUDE_CODE_FORCE_TERMINAL_IMAGES";
const HOOK_TIMEOUT_SECONDS: u32 = 5;
/// While the user does not answer a session that another one started, that one
/// can deny the request. Claude Code asks the user at the same time.
const REQUEST_TIMEOUT_SECONDS: u32 = 24 * 60 * 60;
const HOOK_EVENTS: [&str; 10] = [
    "UserPromptSubmit",
    "PreToolUse",
    "PermissionRequest",
    "PostToolUse",
    "PostToolUseFailure",
    "SubagentStart",
    "SubagentStop",
    "Stop",
    "StopFailure",
    "Interrupt",
];

/// Markers Claude Code leaves on its child processes. If Boughs is opened from
/// inside a session, a new session must not think it is a child of that one.
const PARENT_SESSION_VARS: [&str; 12] = [
    "CLAUDECODE",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_SSE_PORT",
    "CLAUDE_EFFORT",
    "CLAUDE_PID",
];

/// To create the worktree of a large repository. In milliseconds.
const TOOL_TIMEOUT: u32 = 10 * 60 * 1000;

/// For a session that another one started.
const CHILD_PROMPT: &str = "\
Another Claude Code session, the orchestrator, started this one through Boughs to do part of a \
larger task. Your prompt and the messages that begin with \"Message from the orchestrator\" come \
from it. You are in your own git worktree and branch: work only there, and do not merge or push.

- When you finish, commit your work, call report_done and end your turn. Call it once for each \
task or message that gives you work, even if you failed. The outcome is failed only if you could \
not finish: bad results, such as tests that found a bug, are still succeeded. The orchestrator \
reads only the report, so say what you did, how you checked it and what it needs to know.
- Wait for what you left running in the background before you report.
- If you need a decision or something you do not have, call ask_orchestrator and end your turn. \
The answer comes as a message. Do not ask in your terminal, because nobody may be there.";

pub enum Conversation {
    New,
    /// Claude Code must have saved it, which happens with the first prompt. May
    /// go on with another one.
    Resumed(Option<String>),
}

/// Whether Claude Code has a saved conversation with this ID. Blocks.
pub fn has_conversation(id: Uuid) -> bool {
    config_dir().is_some_and(|folder| is_saved_in(&folder, id))
}

pub fn config_dir() -> Option<PathBuf> {
    env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|home| home.join(".claude")))
}

/// Each project has a folder, named after its path in a way that may change.
fn is_saved_in(config: &Path, id: Uuid) -> bool {
    let Ok(projects) = fs::read_dir(config.join("projects")) else {
        return false;
    };
    let file = format!("{id}.jsonl");
    projects
        .flatten()
        .any(|project| project.path().join(&file).is_file())
}

/// The folder of a conversation is in its first lines.
const FOLDER_WITHIN: u64 = 256 * 1024;

/// Folders where the user has run Claude Code and when, the last one first.
/// Reads nothing else from the conversations. Blocks.
pub fn recent_folders() -> Vec<(PathBuf, DateTime<Utc>)> {
    config_dir().map_or_else(Vec::new, |config| recent_folders_in(&config))
}

fn recent_folders_in(config: &Path) -> Vec<(PathBuf, DateTime<Utc>)> {
    let Ok(projects) = fs::read_dir(config.join("projects")) else {
        return Vec::new();
    };
    let mut folders: Vec<_> = projects
        .flatten()
        .filter_map(|project| {
            let mut conversations: Vec<_> = fs::read_dir(project.path())
                .ok()?
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .is_some_and(|extension| extension == "jsonl")
                })
                .filter_map(|path| Some((fs::metadata(&path).ok()?.modified().ok()?, path)))
                .collect();
            conversations.sort_unstable_by(|a, b| b.cmp(a));
            let used_at = conversations.first()?.0.into();
            let folder = conversations.iter().find_map(|(_, path)| folder_of(path))?;
            Some((folder, used_at))
        })
        .collect();
    folders.sort_unstable_by_key(|(_, used_at)| std::cmp::Reverse(*used_at));
    folders
}

/// Not in the name of the project folder: there, `/` and `-` look the same.
fn folder_of(conversation: &Path) -> Option<PathBuf> {
    #[derive(Deserialize)]
    struct Line {
        cwd: Option<PathBuf>,
    }
    let start = File::open(conversation).ok()?.take(FOLDER_WITHIN);
    BufReader::new(start)
        .lines()
        .map_while(Result::ok)
        .find_map(|line| serde_json::from_str::<Line>(&line).ok()?.cwd)
}

/// Asks Claude Code. The answer has no credentials. Blocks.
pub fn is_signed_in(claude: &ClaudeExecutable) -> Result<bool, AppError> {
    let output = auth_command(claude, "status")
        .stderr(Stdio::null())
        .output()
        .map_err(|error| AppError::Internal(error.to_string()))?;
    // Being signed out is also an error code.
    let status: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| AppError::Internal(format!("claude auth status: {error}")))?;
    Ok(status["loggedIn"] == true)
}

/// Opens the browser. The process ends when the user finishes there. Blocks.
pub fn sign_in(claude: &ClaudeExecutable) -> Result<Child, AppError> {
    auth_command(claude, "login")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| AppError::Internal(error.to_string()))
}

fn auth_command(claude: &ClaudeExecutable, action: &str) -> Command {
    let mut command = Command::new(&claude.program);
    command
        .args(["auth", action])
        .env("PATH", &claude.search_path)
        .stdin(Stdio::null());
    for name in PARENT_SESSION_VARS {
        command.env_remove(name);
    }
    hide_console(&mut command);
    command
}

/// Blocks, because it reads the user's settings.
pub fn command(
    claude: &ClaudeExecutable,
    session: &Session,
    conversation: Conversation,
    hooks: &HookEndpoint,
) -> CommandBuilder {
    let mut command = CommandBuilder::new(&claude.program);
    let (id_option, prompt) = match conversation {
        Conversation::New => ("--session-id", session.prompt.clone()),
        Conversation::Resumed(prompt) => ("--resume", prompt),
    };
    let folder = Path::new(session.working_dir());
    let status_line = status_line::setting(config_dir().as_deref(), folder, &hooks.status_url);
    command.args([id_option, &session.claude_session_id.to_string()]);
    command.args([
        "--settings",
        &settings(hooks, status_line, session.parent_id.is_some()).to_string(),
    ]);
    if let Some(url) = &hooks.tools_url {
        command.args(["--mcp-config", &mcp_config(url).to_string()]);
    }
    if session.parent_id.is_some() {
        command.args(["--append-system-prompt", CHILD_PROMPT]);
    }
    if let Some(prompt) = prompt {
        // After `--`, a prompt that starts with a dash is not read as an option.
        command.args(["--", &prompt]);
    }
    command.cwd(session.working_dir());
    command.env("PATH", status_line::search_path(&claude.search_path));
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    if pty::passes_images() {
        set_default(&mut command, IMAGES_VAR, "1");
    }
    // Otherwise Claude Code does not know that this terminal has links, and writes
    // only their text.
    set_default(&mut command, "FORCE_HYPERLINK", "1");
    command.env(TOKEN_VAR, &hooks.token);
    for name in PARENT_SESSION_VARS {
        command.env_remove(name);
    }
    command
}

/// Keeps what the user chose.
fn set_default(command: &mut CommandBuilder, name: &str, value: &str) {
    if command.get_env(name).is_none() {
        command.env(name, value);
    }
}

/// Claude Code adds these hooks to the ones the user already has. The status
/// line replaces the user's, so it must include it.
fn settings(hooks: &HookEndpoint, status_line: Option<Value>, is_child: bool) -> Value {
    let handler = |timeout: u32| {
        json!([{
            "hooks": [{
                "type": "http",
                "url": hooks.url,
                "headers": { "Authorization": format!("Bearer ${TOKEN_VAR}") },
                "allowedEnvVars": [TOKEN_VAR],
                "timeout": timeout,
            }]
        }])
    };
    let events = HOOK_EVENTS.map(|event| {
        let timeout = if is_child && event == "PermissionRequest" {
            REQUEST_TIMEOUT_SECONDS
        } else {
            HOOK_TIMEOUT_SECONDS
        };
        (event.to_string(), handler(timeout))
    });
    let mut settings = json!({ "hooks": Value::Object(events.into_iter().collect()) });
    if let Some(status_line) = status_line {
        settings["statusLine"] = status_line;
    }
    if hooks.tools_url.is_some() {
        let free = FREE_TOOLS.map(|tool| format!("{}{tool}", tool_prefix()));
        settings["permissions"] = json!({ "allow": free });
    }
    settings
}

fn mcp_config(url: &str) -> Value {
    let server = json!({
        "type": "http",
        "url": url,
        "headers": { "Authorization": format!("Bearer ${{{TOKEN_VAR}}}") },
        "timeout": TOOL_TIMEOUT,
        // Otherwise the agent has to search for the tools before using them.
        "alwaysLoad": true,
    });
    json!({ "mcpServers": { mcp::SERVER: server } })
}

/// Claude Code puts it before the name of each tool.
fn tool_prefix() -> String {
    format!("mcp__{}__", mcp::SERVER)
}

/// Where Claude Code saves the tools the user allowed for good.
pub fn settings_files(session: &Session) -> Vec<PathBuf> {
    let folders =
        [&session.repo_path, session.working_dir()].map(|dir| Path::new(dir).join(".claude"));
    let in_project = folders
        .iter()
        .flat_map(|folder| ["settings.local.json", "settings.json"].map(|name| folder.join(name)));
    let of_user = config_dir().map(|folder| folder.join("settings.json"));
    in_project.chain(of_user).collect()
}

/// Why the user has to be asked about a tool of Boughs, even if their
/// permission mode would not ask. `None` for other tools and for the ones they
/// allowed for good. Blocks.
pub fn ask_reason(tool_name: &str, settings_files: &[PathBuf]) -> Option<&'static str> {
    let prefix = tool_prefix();
    let reason = permission_reason(tool_name.strip_prefix(&prefix)?)?;
    let every_tool = [
        prefix.trim_end_matches('_').to_string(),
        format!("{prefix}*"),
    ];
    let allows = |file: &PathBuf| {
        let settings: Option<Value> = fs::read(file)
            .ok()
            .and_then(|content| serde_json::from_slice(&content).ok());
        settings.is_some_and(|settings| {
            let rules = settings["permissions"]["allow"].as_array();
            rules
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .any(|rule| rule == tool_name || every_tool.iter().any(|every| every == rule))
        })
    };
    (!settings_files.iter().any(allows)).then_some(reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_saved_conversation_in_any_project() {
        let config = tempfile::TempDir::new().unwrap();
        let (saved, unknown) = (Uuid::new_v4(), Uuid::new_v4());
        assert!(!is_saved_in(config.path(), saved));

        let project = config.path().join("projects").join("-some-project");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join(format!("{saved}.jsonl")), "").unwrap();
        assert!(is_saved_in(config.path(), saved));
        assert!(!is_saved_in(config.path(), unknown));
    }

    #[test]
    fn a_default_does_not_replace_what_the_user_chose() {
        let name = "BOUGHS_TEST_DEFAULT";
        let mut command = CommandBuilder::new("claude");
        set_default(&mut command, name, "1");
        assert_eq!(command.get_env(name), Some("1".as_ref()));
        command.env(name, "0");
        set_default(&mut command, name, "1");
        assert_eq!(command.get_env(name), Some("0".as_ref()));
    }

    #[test]
    fn asks_about_a_tool_until_the_user_allows_it_for_good() {
        let folder = tempfile::TempDir::new().unwrap();
        let files = ["none.json", "settings.json"].map(|name| folder.path().join(name));
        let allow = |rule: &str| {
            let settings = json!({ "permissions": { "allow": ["Bash(ls)", rule] } });
            fs::write(&files[1], settings.to_string()).unwrap();
        };
        let asks = |tool: &str| ask_reason(tool, &files).is_some();

        assert!(asks("mcp__boughs__create_session"));
        assert!(!asks("mcp__boughs__list_sessions"));
        assert!(!asks("mcp__other__create_session"));
        assert!(!asks("Bash"));

        allow("mcp__boughs__create_session");
        assert!(!asks("mcp__boughs__create_session"));
        assert!(asks("mcp__boughs__merge_session"));
        for rule in ["mcp__boughs", "mcp__boughs__*"] {
            allow(rule);
            assert!(!asks("mcp__boughs__merge_session"), "{rule}");
        }
    }

    #[test]
    fn finds_where_claude_code_was_used() {
        let config = tempfile::TempDir::new().unwrap();
        assert_eq!(recent_folders_in(config.path()), []);

        let save = |project: &str, name: &str, content: &str, age: u64| {
            let folder = config.path().join("projects").join(project);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(name), content).unwrap();
            let time = std::time::SystemTime::now() - std::time::Duration::from_secs(age);
            let file = File::options().write(true).open(folder.join(name)).unwrap();
            file.set_modified(time).unwrap();
        };
        let with_folder = |cwd| format!("not json\n{{\"type\":\"mode\"}}\n{{\"cwd\":\"{cwd}\"}}\n");
        save("-code-a-b", "old.jsonl", &with_folder("/code/a-b"), 500);
        // The last conversation may not have the folder yet.
        save("-code-a-b", "new.jsonl", "{\"type\":\"mode\"}", 10);
        save("-code-c", "one.jsonl", &with_folder("/code/c"), 100);
        save("-code-d", "notes.txt", &with_folder("/code/d"), 1);
        save("-code-e", "empty.jsonl", "", 1);

        let folders = recent_folders_in(config.path());
        let paths: Vec<_> = folders.iter().map(|(path, _)| path.as_path()).collect();
        assert_eq!(paths, [Path::new("/code/a-b"), Path::new("/code/c")]);
    }
}
