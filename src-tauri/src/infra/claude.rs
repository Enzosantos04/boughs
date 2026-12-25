use portable_pty::CommandBuilder;

use crate::{domain::session::Session, infra::executables::ClaudeExecutable};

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

pub fn command(claude: &ClaudeExecutable, session: &Session) -> CommandBuilder {
    let mut command = CommandBuilder::new(&claude.program);
    command.args(["--session-id", &session.claude_session_id.to_string()]);
    if let Some(prompt) = &session.prompt {
        // After `--`, a prompt that starts with a dash is not read as an option.
        command.args(["--", prompt]);
    }
    command.cwd(session.working_dir());
    command.env("PATH", &claude.search_path);
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    for name in PARENT_SESSION_VARS {
        command.env_remove(name);
    }
    command
}
