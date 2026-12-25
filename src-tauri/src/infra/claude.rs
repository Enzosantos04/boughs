use std::{
    env, fs,
    path::{Path, PathBuf},
};

use portable_pty::CommandBuilder;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    domain::session::Session,
    infra::{executables::ClaudeExecutable, hook_server::HookEndpoint, status_line},
};

/// The token goes in the environment because other users can see command lines.
pub const TOKEN_VAR: &str = "BOUGHS_HOOK_TOKEN";
const HOOK_TIMEOUT_SECONDS: u32 = 5;
const HOOK_EVENTS: [&str; 8] = [
    "UserPromptSubmit",
    "PreToolUse",
    "PermissionRequest",
    "PostToolUse",
    "PostToolUseFailure",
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

pub enum Conversation {
    New,
    /// Claude Code must have saved it, which happens with the first prompt.
    Resumed,
}

/// Whether Claude Code has a saved conversation with this ID. Blocks.
pub fn has_conversation(id: Uuid) -> bool {
    config_dir().is_some_and(|folder| is_saved_in(&folder, id))
}

fn config_dir() -> Option<PathBuf> {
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

/// Blocks, because it reads the user's settings.
pub fn command(
    claude: &ClaudeExecutable,
    session: &Session,
    conversation: Conversation,
    hooks: &HookEndpoint,
) -> CommandBuilder {
    let mut command = CommandBuilder::new(&claude.program);
    let (id_option, prompt) = match conversation {
        Conversation::New => ("--session-id", session.prompt.as_ref()),
        Conversation::Resumed => ("--resume", None),
    };
    let folder = Path::new(session.working_dir());
    let status_line = status_line::setting(config_dir().as_deref(), folder, &hooks.status_url);
    command.args([id_option, &session.claude_session_id.to_string()]);
    command.args(["--settings", &settings(hooks, status_line).to_string()]);
    if let Some(prompt) = prompt {
        // After `--`, a prompt that starts with a dash is not read as an option.
        command.args(["--", prompt]);
    }
    command.cwd(session.working_dir());
    command.env("PATH", &claude.search_path);
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env(TOKEN_VAR, &hooks.token);
    for name in PARENT_SESSION_VARS {
        command.env_remove(name);
    }
    command
}

/// Claude Code adds these hooks to the ones the user already has. The status
/// line replaces the user's, so it must include it.
fn settings(hooks: &HookEndpoint, status_line: Option<Value>) -> Value {
    let handler = json!([{
        "hooks": [{
            "type": "http",
            "url": hooks.url,
            "headers": { "Authorization": format!("Bearer ${TOKEN_VAR}") },
            "allowedEnvVars": [TOKEN_VAR],
            "timeout": HOOK_TIMEOUT_SECONDS,
        }]
    }]);
    let events = HOOK_EVENTS.map(|event| (event.to_string(), handler.clone()));
    let mut settings = json!({ "hooks": Value::Object(events.into_iter().collect()) });
    if let Some(status_line) = status_line {
        settings["statusLine"] = status_line;
    }
    settings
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
}
