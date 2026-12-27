use serde_json::Value;

use crate::domain::{
    hook::{HookEvent, HookNotice, ToolUse},
    session::{SessionStatus, StatusChange},
};

/// An agent that Claude Code runs inside a session.
#[derive(Debug, Clone, PartialEq)]
pub struct Subagent {
    pub id: String,
    /// The subagent that started it. `None` if it was the session.
    pub parent_id: Option<String>,
    pub name: String,
    pub status: SessionStatus,
    /// Oldest first. The first one is when it started.
    pub changes: Vec<StatusChange>,
    /// The last tool it used.
    pub activity: Option<ToolUse>,
    /// It goes on after the turn that started it.
    in_background: bool,
}

impl Subagent {
    fn change(&mut self, status: SessionStatus) {
        if self.status != status {
            self.status = status;
            self.changes.push(StatusChange::now(status));
        }
    }
}

/// A call to start a subagent, which has its name but not its ID.
struct Call {
    caller: Option<String>,
    tool: ToolUse,
}

/// The subagents of an open session. Keeps the ones that ended until others
/// start with none at work.
#[derive(Default)]
pub struct Subagents {
    calls: Vec<Call>,
    /// Oldest first.
    agents: Vec<Subagent>,
}

impl Subagents {
    pub fn all(&self) -> &[Subagent] {
        &self.agents
    }

    pub fn apply(&mut self, notice: &HookNotice) {
        let caller = &notice.agent_id;
        match &notice.event {
            HookEvent::ToolStarted(tool) => {
                if starts_subagent(tool) {
                    self.calls.push(Call {
                        caller: caller.clone(),
                        tool: tool.clone(),
                    });
                }
                if let Some(agent) = self.find(caller) {
                    // One that had ended can take another message.
                    agent.change(SessionStatus::Working);
                    agent.activity = Some(tool.clone());
                }
            }
            // The call failed or was denied.
            HookEvent::ToolFinished(tool) => {
                self.calls
                    .retain(|call| call.caller != *caller || call.tool != *tool);
            }
            HookEvent::SubagentStarted { kind } => self.start(caller, kind),
            HookEvent::SubagentLaunched {
                tool,
                id,
                in_background,
            } => {
                // Several of the same kind may start in another order.
                if let Some(agent) = self.agents.iter_mut().find(|agent| agent.id == *id) {
                    agent.name = name(tool, &agent.name);
                    agent.parent_id.clone_from(caller);
                    agent.in_background = *in_background;
                }
            }
            HookEvent::SubagentFinished => {
                if let Some(agent) = self.find(caller) {
                    agent.change(SessionStatus::Done);
                    agent.activity = None;
                }
            }
            HookEvent::TurnFinished { subagents, .. } => {
                self.end(|agent| !subagents.contains(&agent.id));
            }
            HookEvent::TurnFailed { .. } | HookEvent::Interrupted => {
                self.end(|agent| !agent.in_background);
            }
            HookEvent::PromptSubmitted | HookEvent::PermissionRequested(_) => {}
        }
    }

    /// Takes which ones wait for the user, which may change without a notice.
    pub fn set_waiting(&mut self, is_waiting: impl Fn(&str) -> bool) {
        for agent in self
            .agents
            .iter_mut()
            .filter(|agent| agent.status.is_busy())
        {
            agent.change(if is_waiting(&agent.id) {
                SessionStatus::NeedsYou
            } else {
                SessionStatus::Working
            });
        }
    }

    fn start(&mut self, id: &Option<String>, kind: &str) {
        let Some(id) = id else { return };
        if let Some(agent) = self.agents.iter_mut().find(|agent| agent.id == *id) {
            agent.change(SessionStatus::Working);
            return;
        }
        let same_kind = |call: &Call| {
            let asked = call.tool.input["subagent_type"].as_str();
            asked.is_none_or(|asked| asked == kind)
        };
        // Claude Code also has some for itself, which nobody asked for.
        let Some(index) = self.calls.iter().position(same_kind) else {
            return;
        };
        let Call { caller, tool } = self.calls.remove(index);
        if !self.agents.iter().any(|agent| agent.status.is_busy()) {
            self.agents.clear();
        }
        self.agents.push(Subagent {
            id: id.clone(),
            parent_id: caller,
            name: name(&tool, kind),
            status: SessionStatus::Working,
            changes: vec![StatusChange::now(SessionStatus::Working)],
            activity: None,
            in_background: false,
        });
    }

    /// For the ones that stopped without a notice, such as when the user interrupts.
    fn end(&mut self, has_ended: impl Fn(&Subagent) -> bool) {
        self.calls.clear();
        for agent in &mut self.agents {
            if agent.status.is_busy() && has_ended(agent) {
                agent.change(SessionStatus::Stopped);
                agent.activity = None;
            }
        }
    }

    fn find(&mut self, id: &Option<String>) -> Option<&mut Subagent> {
        let id = id.as_ref()?;
        self.agents.iter_mut().find(|agent| agent.id == *id)
    }
}

fn starts_subagent(tool: &ToolUse) -> bool {
    // The second one is from older versions.
    matches!(tool.name.as_str(), "Agent" | "Task")
}

fn name(tool: &ToolUse, or: &str) -> String {
    let description = tool.input.get("description").and_then(Value::as_str);
    description.unwrap_or(or).to_string()
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use uuid::Uuid;

    use super::*;

    const KIND: &str = "general-purpose";

    fn call(name: &str) -> ToolUse {
        ToolUse {
            name: "Agent".into(),
            input: json!({ "description": name, "subagent_type": KIND }),
        }
    }

    fn apply(subagents: &mut Subagents, agent_id: Option<&str>, event: HookEvent) {
        subagents.apply(&HookNotice {
            conversation_id: Uuid::nil(),
            agent_id: agent_id.map(Into::into),
            event,
        });
    }

    fn start(subagents: &mut Subagents, caller: Option<&str>, id: &str) {
        apply(subagents, caller, HookEvent::ToolStarted(call(id)));
        let kind = KIND.into();
        apply(subagents, Some(id), HookEvent::SubagentStarted { kind });
    }

    fn launched(name: &str, id: &str) -> HookEvent {
        HookEvent::SubagentLaunched {
            tool: call(name),
            id: id.into(),
            in_background: true,
        }
    }

    fn turn_finished(running: &[&str]) -> HookEvent {
        HookEvent::TurnFinished {
            message: None,
            background: Vec::new(),
            subagents: running.iter().map(ToString::to_string).collect(),
        }
    }

    fn statuses(subagents: &Subagents) -> Vec<(&str, SessionStatus)> {
        let agents = subagents.all().iter();
        agents
            .map(|agent| (agent.name.as_str(), agent.status))
            .collect()
    }

    #[test]
    fn follows_the_ones_that_go_on_after_the_turn() {
        let mut subagents = Subagents::default();
        start(&mut subagents, None, "a");
        start(&mut subagents, None, "b");
        start(&mut subagents, Some("b"), "c");
        assert_eq!(subagents.all()[0].parent_id, None);
        assert_eq!(subagents.all()[2].parent_id.as_deref(), Some("b"));

        apply(&mut subagents, None, turn_finished(&["a", "b"]));
        apply(&mut subagents, Some("a"), HookEvent::SubagentFinished);
        let expected = [
            ("a", SessionStatus::Done),
            ("b", SessionStatus::Working),
            ("c", SessionStatus::Stopped),
        ];
        assert_eq!(statuses(&subagents), expected);
    }

    #[test]
    fn gives_each_one_its_name_even_if_they_start_in_another_order() {
        let mut subagents = Subagents::default();
        for name in ["cats", "dogs"] {
            apply(&mut subagents, None, HookEvent::ToolStarted(call(name)));
        }
        for id in ["2", "1"] {
            let kind = KIND.into();
            apply(
                &mut subagents,
                Some(id),
                HookEvent::SubagentStarted { kind },
            );
        }
        apply(&mut subagents, None, launched("cats", "1"));
        apply(&mut subagents, None, launched("dogs", "2"));
        let names: Vec<_> = subagents
            .all()
            .iter()
            .map(|agent| (agent.id.as_str(), agent.name.as_str()))
            .collect();
        assert_eq!(names, [("2", "dogs"), ("1", "cats")]);
    }

    #[test]
    fn leaves_out_the_ones_that_nobody_asked_for() {
        let mut subagents = Subagents::default();
        apply(&mut subagents, None, HookEvent::ToolStarted(call("denied")));
        apply(
            &mut subagents,
            None,
            HookEvent::ToolFinished(call("denied")),
        );
        let kind = KIND.into();
        apply(
            &mut subagents,
            Some("x"),
            HookEvent::SubagentStarted { kind },
        );
        assert!(subagents.all().is_empty());
    }

    #[test]
    fn an_interruption_only_ends_the_ones_in_the_turn() {
        let mut subagents = Subagents::default();
        start(&mut subagents, None, "a");
        start(&mut subagents, None, "b");
        apply(&mut subagents, None, launched("b", "b"));
        apply(&mut subagents, None, HookEvent::Interrupted);
        let expected = [("a", SessionStatus::Stopped), ("b", SessionStatus::Working)];
        assert_eq!(statuses(&subagents), expected);
    }

    #[test]
    fn a_new_group_replaces_the_one_that_ended() {
        let mut subagents = Subagents::default();
        start(&mut subagents, None, "a");
        start(&mut subagents, None, "b");
        apply(&mut subagents, Some("a"), HookEvent::SubagentFinished);
        start(&mut subagents, None, "c");
        assert_eq!(subagents.all().len(), 3);
        for id in ["b", "c"] {
            apply(&mut subagents, Some(id), HookEvent::SubagentFinished);
        }
        start(&mut subagents, None, "d");
        assert_eq!(statuses(&subagents), [("d", SessionStatus::Working)]);
    }

    #[test]
    fn shows_which_one_waits_for_the_user() {
        let mut subagents = Subagents::default();
        start(&mut subagents, None, "a");
        start(&mut subagents, None, "b");
        subagents.set_waiting(|id| id == "b");
        assert_eq!(subagents.all()[1].status, SessionStatus::NeedsYou);
        subagents.set_waiting(|_| false);
        assert_eq!(subagents.all()[1].status, SessionStatus::Working);
        assert_eq!(subagents.all()[1].changes.len(), 3);
        assert_eq!(subagents.all()[0].changes.len(), 1);
    }
}
