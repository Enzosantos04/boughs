use std::path::Path;

use portable_pty::CommandBuilder;

use crate::infra::executables::ClaudeExecutable;

/// Marcas que o Claude Code deixa nos processos filhos. Se a ADE for aberta de
/// dentro de uma sessão, a nova não pode se achar filha daquela.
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

pub fn command(claude: &ClaudeExecutable, cwd: &Path) -> CommandBuilder {
    let mut command = CommandBuilder::new(&claude.program);
    command.cwd(cwd);
    command.env("PATH", &claude.search_path);
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    for name in PARENT_SESSION_VARS {
        command.env_remove(name);
    }
    command
}
