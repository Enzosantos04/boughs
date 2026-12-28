use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use serde::Deserialize;
use tokio::sync::oneshot;

use crate::domain::session::{Outcome, SessionId};

/// What a session can ask Boughs to do. The names are the ones the agent sees.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "name", content = "arguments", rename_all = "snake_case")]
pub enum ToolCall {
    /// With one or the other.
    CreateSession {
        prompt: Option<String>,
        task_id: Option<TaskId>,
    },
    ListSessions {},
    ReadSession {
        session_id: SessionId,
    },
    SendMessage {
        session_id: SessionId,
        message: String,
        #[serde(default)]
        interrupt: bool,
    },
    DenyPermission {
        session_id: SessionId,
        reason: String,
    },
    MergeSession {
        session_id: SessionId,
        commit_message: Option<String>,
    },
    CloseSession {
        session_id: SessionId,
    },
    CreateTask {
        prompt: String,
        #[serde(default)]
        depends_on: Vec<TaskId>,
    },
    ListTasks {},
    RemoveTask {
        task_id: TaskId,
    },
    AskOrchestrator {
        question: String,
    },
    ReportDone {
        outcome: Outcome,
        report: String,
    },
}

/// Tools for a session that another one started. The rest is for the ones that
/// can start others.
pub const CHILD_TOOLS: [&str; 2] = ["ask_orchestrator", "report_done"];

/// Tools that change nothing outside the plan and the conversation between the
/// sessions, so the user is not asked about them.
pub const FREE_TOOLS: [&str; 7] = [
    "list_sessions",
    "read_session",
    "create_task",
    "list_tasks",
    "remove_task",
    "ask_orchestrator",
    "report_done",
];

/// Why the user has to allow a tool. `None` if they do not.
pub fn permission_reason(tool: &str) -> Option<&'static str> {
    match tool {
        "create_session" => Some("It starts another session, which uses your plan."),
        "send_message" => Some("It gives another session more work, which uses your plan."),
        "deny_permission" => Some("It denies what another session asked you."),
        "merge_session" => Some("It merges another session into the branch of this one."),
        "close_session" => Some("It ends another session and takes it off the timeline."),
        _ => None,
    }
}

/// Which tools a session gets.
#[derive(Debug, Clone, Default)]
pub struct ToolAccess {
    /// Whether it can start other sessions.
    pub starts_others: bool,
    /// Whether another one started it.
    pub is_child: bool,
    /// The Claude Code settings where the user may have allowed the tools for good.
    pub settings_files: Vec<PathBuf>,
    pub reminder: Reminder,
}

/// Whether a session has to be reminded, at the end of its turn, that another
/// one waits for its report. Shared between who knows that and who tells it.
#[derive(Debug, Clone, Default)]
pub struct Reminder(Arc<AtomicBool>);

impl Reminder {
    pub fn set(&self, needed: bool) {
        self.0.store(needed, Ordering::SeqCst);
    }

    /// Only once each time it is set, so that it never holds a session.
    pub fn take(&self) -> bool {
        self.0.swap(false, Ordering::SeqCst)
    }
}

impl ToolAccess {
    pub fn includes(&self, tool: &str) -> bool {
        if CHILD_TOOLS.contains(&tool) {
            self.is_child
        } else {
            self.starts_others
        }
    }
}

#[derive(Debug)]
pub struct ToolRequest {
    pub caller: SessionId,
    pub call: ToolCall,
    /// Text for the agent. Closed if it gave up waiting.
    pub reply: oneshot::Sender<Result<String, String>>,
}

/// What the session that started another one has to know about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    /// Its turn is over and it had reported the end of its work.
    Reported,
    /// Its turn is over, but it neither reported nor asked anything.
    Quiet {
        last_message: Option<String>,
        /// What still runs in the background.
        background: Vec<String>,
    },
    /// Its turn ended with an API error.
    Failed { code: Option<String> },
    /// It waits for the user for some time already.
    NeedsUser {
        request: Option<String>,
        number: usize,
    },
    /// Claude Code said nothing since it opened.
    NotStarted,
    /// Its process is gone, and nobody had asked for that.
    Ended,
}

pub type TaskId = i64;

/// Work that a session plans to give to another one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: TaskId,
    pub prompt: String,
    /// The tasks that must succeed first.
    pub depends_on: Vec<TaskId>,
    /// The last session that got it.
    pub session_id: Option<SessionId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    /// Waits for another task.
    Blocked,
    Ready,
    Running,
    Succeeded,
    Failed,
    /// Its session ended without a report.
    Stopped,
}

impl TaskStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Blocked => "Blocked",
            Self::Ready => "Ready",
            Self::Running => "Running",
            Self::Succeeded => "Succeeded",
            Self::Failed => "Failed",
            Self::Stopped => "Stopped",
        }
    }
}

/// How each task is. `of_session` tells about one that has a session.
pub fn task_statuses(
    tasks: &[Task],
    of_session: impl Fn(SessionId) -> TaskStatus,
) -> Vec<TaskStatus> {
    let started: Vec<_> = tasks
        .iter()
        .map(|task| task.session_id.map(&of_session))
        .collect();
    // A task that was removed holds nothing back.
    let has_succeeded = |id: &TaskId| {
        let index = tasks.iter().position(|task| task.id == *id);
        index.is_none_or(|index| started[index] == Some(TaskStatus::Succeeded))
    };
    let status = |(task, started): (&Task, &Option<TaskStatus>)| {
        started.unwrap_or_else(|| {
            if task.depends_on.iter().all(has_succeeded) {
                TaskStatus::Ready
            } else {
                TaskStatus::Blocked
            }
        })
    };
    tasks.iter().zip(&started).map(status).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_waits_for_the_ones_it_depends_on() {
        let (first, second) = (SessionId::generate(), SessionId::generate());
        let task = |id, depends_on: &[TaskId], session_id| Task {
            id,
            prompt: String::new(),
            depends_on: depends_on.to_vec(),
            session_id,
        };
        let tasks = [
            task(1, &[], Some(first)),
            task(2, &[], Some(second)),
            task(3, &[1], None),
            task(4, &[1, 2], None),
            // The other one was removed.
            task(5, &[9], None),
        ];
        let statuses = task_statuses(&tasks, |id| {
            if id == first {
                TaskStatus::Succeeded
            } else {
                TaskStatus::Running
            }
        });
        use TaskStatus::*;
        assert_eq!(statuses, [Succeeded, Running, Ready, Blocked, Ready]);
    }
}
