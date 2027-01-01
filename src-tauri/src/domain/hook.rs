use serde_json::Value;
use uuid::Uuid;

use crate::domain::usage::UsageWindow;

const DETAIL_CHARS: usize = 200;
/// Input fields that best describe a tool call, in order of preference.
const DETAIL_FIELDS: [&str; 12] = [
    "command",
    "file_path",
    "notebook_path",
    "pattern",
    "url",
    "query",
    "description",
    "prompt",
    "message",
    "reason",
    "question",
    "report",
];

/// What reaches Boughs from a session.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionReport {
    Notice(HookNotice),
    /// About the account, not only about the session.
    Usage(Vec<UsageWindow>),
}

/// What Claude Code reports about a session.
#[derive(Debug, Clone, PartialEq)]
pub struct HookNotice {
    /// Changes when the user starts over with `/clear`.
    pub conversation_id: Uuid,
    /// Set when it comes from a subagent.
    pub agent_id: Option<String>,
    pub event: HookEvent,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HookEvent {
    PromptSubmitted,
    ToolStarted(ToolUse),
    /// Also covers questions and plans, which wait for the user in the same way.
    PermissionRequested(ToolUse),
    /// Whether it worked or not.
    ToolFinished(ToolUse),
    /// The end of the call that started a subagent.
    SubagentLaunched {
        tool: ToolUse,
        id: String,
        /// The subagent goes on after the call.
        in_background: bool,
    },
    /// It is the one that the notice comes from.
    SubagentStarted {
        kind: String,
    },
    SubagentFinished,
    TurnFinished {
        /// What the agent said at the end.
        message: Option<String>,
        /// What still runs in the background, in words.
        background: Vec<String>,
        /// IDs of the subagents among them.
        subagents: Vec<String>,
    },
    TurnFailed {
        reason: String,
    },
    /// By the user, including when they deny a permission.
    Interrupted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolUse {
    pub name: String,
    pub input: Value,
}

impl ToolUse {
    /// Tools that ask the user something in more than one step.
    pub fn is_question(&self) -> bool {
        matches!(self.name.as_str(), "AskUserQuestion" | "ExitPlanMode")
    }

    /// Starts an agent inside the session. The second name is from older versions.
    pub fn starts_subagent(&self) -> bool {
        matches!(self.name.as_str(), "Agent" | "Task")
    }

    /// Whether that agent would do work that a session of its own can do. The
    /// others are for something specific, such as only searching.
    pub fn starts_worker(&self) -> bool {
        let kind = self.input["subagent_type"].as_str();
        self.starts_subagent()
            && kind.is_none_or(|kind| matches!(kind, "general-purpose" | "claude" | "fork"))
    }

    /// Claude Code adds the answers to the input of a question.
    pub fn is_same_call(&self, other: &Self) -> bool {
        self.name == other.name && (self.is_question() || self.input == other.input)
    }

    /// One line on what the call is about. Paths inside `dir` are relative to it.
    pub fn detail(&self, dir: &str) -> Option<String> {
        let text = match self.name.as_str() {
            "AskUserQuestion" => self.input["questions"][0]["question"].as_str(),
            _ => DETAIL_FIELDS
                .iter()
                .find_map(|field| self.input[field].as_str()),
        }?;
        let text = text
            .strip_prefix(dir)
            .and_then(|path| path.strip_prefix(['/', '\\']))
            .unwrap_or(text);
        let line = text.lines().find(|line| !line.trim().is_empty())?;
        Some(line.trim().chars().take(DETAIL_CHARS).collect())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn detail(name: &str, input: Value) -> Option<String> {
        let tool = ToolUse {
            name: name.into(),
            input,
        };
        tool.detail("/work/tree")
    }

    #[test]
    fn tells_a_worker_from_other_subagents() {
        let starts = |name: &str, input| {
            let name = name.into();
            ToolUse { name, input }.starts_worker()
        };
        assert!(starts("Agent", json!({ "prompt": "Fix it" })));
        assert!(starts(
            "Task",
            json!({ "subagent_type": "general-purpose" })
        ));
        assert!(!starts("Agent", json!({ "subagent_type": "Explore" })));
        assert!(!starts("Bash", json!({ "command": "ls" })));
    }

    #[test]
    fn describes_tool_calls_in_one_line() {
        assert_eq!(
            detail(
                "Bash",
                json!({ "description": "Run", "command": "\n npm test\nls" })
            ),
            Some("npm test".into())
        );
        assert_eq!(
            detail("Edit", json!({ "file_path": "/work/tree/src/a.ts" })),
            Some("src/a.ts".into())
        );
        assert_eq!(
            detail("Read", json!({ "file_path": "/work/trees/a.ts" })),
            Some("/work/trees/a.ts".into())
        );
        assert_eq!(
            detail(
                "AskUserQuestion",
                json!({ "questions": [{ "question": "Red?" }] })
            ),
            Some("Red?".into())
        );
        assert_eq!(
            detail("Agent", json!({ "prompt": "Long", "description": "Short" })),
            Some("Short".into())
        );
        assert_eq!(detail("ExitPlanMode", json!({})), None);
        assert_eq!(detail("Bash", Value::Null), None);
    }
}
