use crate::domain::{
    hook::{HookEvent, HookNotice, ToolUse},
    session::SessionStatus,
};

struct Request {
    /// Counts from the first one of the session.
    number: usize,
    agent_id: Option<String>,
    tool: ToolUse,
}

/// Works out the status of an open session from what Claude Code reports.
pub struct StatusTracker {
    /// Status of the main conversation, leaving out what waits for the user.
    turn: SessionStatus,
    /// Waiting for the user, oldest first. Subagents can ask at any moment.
    requests: Vec<Request>,
    activity: Option<ToolUse>,
    failure: Option<String>,
    last_message: Option<String>,
    background: Vec<String>,
    prompts: usize,
    asked: usize,
}

impl Default for StatusTracker {
    fn default() -> Self {
        Self {
            turn: SessionStatus::Starting,
            requests: Vec::new(),
            activity: None,
            failure: None,
            last_message: None,
            background: Vec::new(),
            prompts: 0,
            asked: 0,
        }
    }
}

impl StatusTracker {
    /// For a session that opens again, already in this status.
    pub fn starting_as(turn: SessionStatus) -> Self {
        Self {
            turn,
            ..Self::default()
        }
    }

    pub fn status(&self) -> SessionStatus {
        if self.requests.is_empty() {
            self.turn
        } else {
            SessionStatus::NeedsYou
        }
    }

    /// What the session waits for or, if it is working, the last tool it used.
    pub fn activity(&self) -> Option<&ToolUse> {
        match self.requests.first() {
            Some(request) => Some(&request.tool),
            None if self.turn == SessionStatus::Working => self.activity.as_ref(),
            None => None,
        }
    }

    /// Error code of the last turn, if it failed.
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// What the agent said at the end of its last turn.
    pub fn last_message(&self) -> Option<&str> {
        self.last_message.as_deref()
    }

    /// What still runs since the last turn.
    pub fn background(&self) -> &[String] {
        &self.background
    }

    /// Which request waits for the user, if any.
    pub fn request(&self) -> Option<usize> {
        self.requests.first().map(|request| request.number)
    }

    /// What a subagent waits for, if it is waiting for the user.
    pub fn request_of(&self, agent_id: &str) -> Option<&ToolUse> {
        self.requests
            .iter()
            .find(|request| request.agent_id.as_deref() == Some(agent_id))
            .map(|request| &request.tool)
    }

    /// How many prompts Claude Code took.
    pub fn prompts(&self) -> usize {
        self.prompts
    }

    pub fn apply(&mut self, notice: HookNotice) {
        let HookNotice {
            agent_id, event, ..
        } = notice;
        match event {
            HookEvent::PromptSubmitted => {
                self.start_turn(SessionStatus::Working, &agent_id);
                self.prompts += 1;
            }
            HookEvent::TurnFinished {
                message,
                background,
                ..
            } => {
                self.start_turn(SessionStatus::Done, &agent_id);
                self.last_message = message;
                self.background = background;
            }
            HookEvent::TurnFailed { reason } => {
                self.start_turn(SessionStatus::Failed, &agent_id);
                self.failure = Some(reason);
            }
            HookEvent::Interrupted => {
                self.start_turn(SessionStatus::Done, &agent_id);
                self.requests.clear();
            }
            // Subagents show their own.
            HookEvent::ToolStarted(tool) if agent_id.is_none() => self.activity = Some(tool),
            HookEvent::ToolStarted(_)
            | HookEvent::SubagentStarted { .. }
            | HookEvent::SubagentFinished => {}
            HookEvent::PermissionRequested(tool) => {
                self.asked += 1;
                self.requests.push(Request {
                    number: self.asked,
                    agent_id,
                    tool,
                });
            }
            HookEvent::ToolFinished(tool) | HookEvent::SubagentLaunched { tool, .. } => {
                let answered = self.requests.iter().position(|request| {
                    request.agent_id == agent_id && request.tool.is_same_call(&tool)
                });
                if let Some(index) = answered {
                    self.requests.remove(index);
                }
            }
        }
    }

    /// The user answered a permission in the terminal. Claude Code only reports
    /// it when the tool finishes, which may take minutes.
    pub fn answer(&mut self) {
        // Questions have several steps, but are reported as soon as they end.
        if self
            .requests
            .first()
            .is_some_and(|request| !request.tool.is_question())
        {
            self.requests.remove(0);
        }
    }

    /// The first request was denied by Boughs, which Claude Code does not report.
    pub fn deny(&mut self) {
        if !self.requests.is_empty() {
            self.requests.remove(0);
        }
    }

    fn start_turn(&mut self, status: SessionStatus, agent_id: &Option<String>) {
        self.turn = status;
        self.activity = None;
        self.failure = None;
        self.last_message = None;
        self.background.clear();
        self.requests
            .retain(|request| request.agent_id != *agent_id);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use uuid::Uuid;

    use super::*;

    fn tool(name: &str, command: &str) -> ToolUse {
        ToolUse {
            name: name.into(),
            input: json!({ "command": command }),
        }
    }

    fn after(steps: impl IntoIterator<Item = (Option<&'static str>, HookEvent)>) -> StatusTracker {
        let mut tracker = StatusTracker::default();
        for (agent_id, event) in steps {
            tracker.apply(HookNotice {
                conversation_id: Uuid::nil(),
                agent_id: agent_id.map(Into::into),
                event,
            });
        }
        tracker
    }

    #[test]
    fn follows_a_turn_with_a_permission() {
        let test = || tool("Bash", "npm test");
        let mut tracker = after([
            (None, HookEvent::PromptSubmitted),
            (None, HookEvent::ToolStarted(test())),
            (None, HookEvent::PermissionRequested(test())),
        ]);
        assert_eq!(tracker.status(), SessionStatus::NeedsYou);
        assert_eq!(tracker.activity(), Some(&test()));
        assert_eq!(tracker.request(), Some(1));

        tracker.answer();
        assert_eq!(tracker.status(), SessionStatus::Working);
        assert_eq!(tracker.activity(), Some(&test()));

        tracker.apply(HookNotice {
            conversation_id: Uuid::nil(),
            agent_id: None,
            event: HookEvent::TurnFinished {
                message: Some("ok".into()),
                background: vec!["npm run dev".into()],
                subagents: Vec::new(),
            },
        });
        assert_eq!(tracker.status(), SessionStatus::Done);
        assert_eq!(tracker.activity(), None);
        assert_eq!(tracker.last_message(), Some("ok"));
        assert_eq!(tracker.background(), ["npm run dev"]);
    }

    #[test]
    fn another_tool_finishing_does_not_answer_the_request() {
        let mut steps = vec![
            (None, HookEvent::PromptSubmitted),
            (None, HookEvent::PermissionRequested(tool("Bash", "rm a"))),
            (None, HookEvent::ToolFinished(tool("Bash", "ls"))),
            (Some("sub"), HookEvent::ToolFinished(tool("Bash", "rm a"))),
        ];
        assert_eq!(after(steps.clone()).status(), SessionStatus::NeedsYou);
        steps.push((None, HookEvent::ToolFinished(tool("Bash", "rm a"))));
        assert_eq!(after(steps).status(), SessionStatus::Working);
    }

    #[test]
    fn a_question_only_ends_when_claude_reports_it() {
        let mut tracker = after([
            (None, HookEvent::PromptSubmitted),
            (
                None,
                HookEvent::PermissionRequested(tool("AskUserQuestion", "")),
            ),
        ]);
        tracker.answer();
        assert_eq!(tracker.status(), SessionStatus::NeedsYou);
    }

    #[test]
    fn a_question_comes_back_with_the_answers_in_its_input() {
        let tracker = after([
            (None, HookEvent::PromptSubmitted),
            (
                None,
                HookEvent::PermissionRequested(tool("AskUserQuestion", "")),
            ),
            (
                None,
                HookEvent::ToolFinished(tool("AskUserQuestion", "answered")),
            ),
        ]);
        assert_eq!(tracker.status(), SessionStatus::Working);
    }

    #[test]
    fn a_subagent_in_the_background_can_ask_after_the_turn() {
        let mut tracker = after([
            (None, HookEvent::PromptSubmitted),
            (
                Some("sub"),
                HookEvent::PermissionRequested(tool("Bash", "ls")),
            ),
            (
                None,
                HookEvent::TurnFinished {
                    message: None,
                    background: Vec::new(),
                    subagents: Vec::new(),
                },
            ),
        ]);
        assert_eq!(tracker.status(), SessionStatus::NeedsYou);
        tracker.answer();
        assert_eq!(tracker.status(), SessionStatus::Done);
    }

    #[test]
    fn denying_ends_the_turn_and_a_new_prompt_clears_the_failure() {
        let denied = after([
            (None, HookEvent::PromptSubmitted),
            (None, HookEvent::PermissionRequested(tool("Bash", "ls"))),
            (None, HookEvent::Interrupted),
        ]);
        assert_eq!(denied.status(), SessionStatus::Done);

        let failed = HookEvent::TurnFailed {
            reason: "rate_limit".into(),
        };
        let tracker = after([(None, failed.clone())]);
        assert_eq!(tracker.status(), SessionStatus::Failed);
        assert_eq!(tracker.failure(), Some("rate_limit"));
        let tracker = after([(None, failed), (None, HookEvent::PromptSubmitted)]);
        assert_eq!(tracker.status(), SessionStatus::Working);
        assert_eq!(tracker.failure(), None);
    }
}
