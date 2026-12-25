use portable_pty::CommandBuilder;
use serde_json::{Value, json};

use crate::{
    domain::session::Session,
    infra::{executables::ClaudeExecutable, hook_server::HookEndpoint},
};

/// The token goes in the environment because other users can see command lines.
const TOKEN_VAR: &str = "BOUGHS_HOOK_TOKEN";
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
    command.args([id_option, &session.claude_session_id.to_string()]);
    command.args(["--settings", &settings(hooks).to_string()]);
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

/// Claude Code adds these hooks to the ones the user already has.
fn settings(hooks: &HookEndpoint) -> Value {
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
    json!({ "hooks": Value::Object(events.into_iter().collect()) })
}
