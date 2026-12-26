//! Lets a session start others and join their work, through the tools it gets,
//! and wakes it when they need it. It only reaches the sessions it started.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::{
    domain::{
        mailbox::Mail,
        orchestration::{News, Task, TaskId, TaskStatus, ToolCall, ToolRequest, task_statuses},
        session::{Outcome, Session, SessionId, SessionOverview, SessionStatus},
        settings::Language,
    },
    error::AppError,
    repositories::task_repository::TaskRepository,
    services::session_service::{Inbox, SessionService},
};

/// Of what one session tells another. `read_session` has the rest.
const MAX_CHARS: usize = 12_000;

struct Orchestrator {
    sessions: Arc<SessionService>,
    tasks: TaskRepository,
}

/// Runs until the sessions can no longer ask for anything.
pub async fn serve(sessions: Arc<SessionService>, tasks: TaskRepository, inbox: Inbox) {
    let Inbox {
        mut calls,
        mut news,
    } = inbox;
    let orchestrator = Arc::new(Orchestrator { sessions, tasks });
    let answering = async {
        while let Some(request) = calls.recv().await {
            // Some take long. They go to the end even if the agent gave up:
            // half a merge is worse.
            tokio::spawn(answer(orchestrator.clone(), request));
        }
    };
    let telling = async {
        while let Some((id, news)) = news.recv().await {
            // Fails only if the session is gone, and then there is nobody to tell.
            let _ = orchestrator.tell(id, news).await;
        }
    };
    tokio::join!(answering, telling);
}

async fn answer(orchestrator: Arc<Orchestrator>, request: ToolRequest) {
    let result = orchestrator.run(request.caller, request.call).await;
    let _ = request.reply.send(match result {
        Ok(Value::String(text)) => Ok(text),
        Ok(value) => Ok(format!("{value:#}")),
        Err(error) => Err(error.to_string()),
    });
}

impl Orchestrator {
    async fn run(&self, caller: SessionId, call: ToolCall) -> Result<Value, AppError> {
        let sessions = &self.sessions;
        match call {
            ToolCall::CreateSession { prompt, task_id } => {
                let id = match (prompt, task_id) {
                    (Some(prompt), None) => sessions.create_child(caller, prompt).await?,
                    (None, Some(task)) => self.start_task(caller, task).await?,
                    _ => return Err(refused("Give either a prompt or a task_id.")),
                };
                let mut description = describe(&sessions.child(caller, id).await?);
                description["next"] = "Start the other independent sessions, if any. Then \
                    there is nothing to do: Boughs wakes you when there is news."
                    .into();
                Ok(description)
            }
            ToolCall::ListSessions {} => {
                let children = sessions.children(caller).await?;
                Ok(children.iter().map(describe).collect())
            }
            ToolCall::ReadSession { session_id } => {
                let child = sessions.child(caller, session_id).await?;
                let mut description = describe(&child);
                if let Some(report) = &child.session.report {
                    description["report"] = report.as_str().into();
                }
                if let Some(message) = &child.last_message {
                    description["last_message"] = message.as_str().into();
                }
                let diff = sessions.diff(session_id).await?;
                description["has_uncommitted_changes"] = diff.uncommitted.into();
                let paths = diff.files.into_iter().map(|file| file.path);
                description["changed_files"] = paths.collect();
                Ok(description)
            }
            ToolCall::SendMessage {
                session_id,
                message,
                interrupt,
            } => {
                let sent = sessions.message_child(caller, session_id, &message, interrupt);
                sent.await?;
                Ok(json!(
                    "Sent. If the session is working, it gets the message when its turn ends. \
                     There is nothing to do about it now: Boughs wakes you when it reports."
                ))
            }
            ToolCall::DenyPermission { session_id, reason } => {
                sessions.deny_child(caller, session_id, &reason).await?;
                Ok(json!("Denied. The session goes on with your reason."))
            }
            ToolCall::MergeSession {
                session_id,
                commit_message,
            } => {
                let message = commit_message.filter(|message| !message.trim().is_empty());
                sessions.merge_child(caller, session_id, message).await?;
                Ok(json!("Merged into your branch. The session has ended."))
            }
            ToolCall::CloseSession { session_id } => {
                sessions.end_child(caller, session_id).await?;
                Ok(json!("The session has ended."))
            }
            ToolCall::CreateTask { prompt, depends_on } => {
                self.plan(caller, prompt.trim(), &depends_on).await
            }
            ToolCall::ListTasks {} => {
                let tasks = self.tasks_of(caller).await?;
                Ok(tasks.iter().map(describe_task).collect())
            }
            ToolCall::RemoveTask { task_id } => {
                self.task(caller, task_id).await?;
                self.tasks.delete(task_id).await?;
                Ok(json!("Removed from your plan."))
            }
            ToolCall::AskOrchestrator { question } => {
                let question = question.trim();
                if question.is_empty() {
                    return Err(refused("The text is empty."));
                }
                let parent = sessions.ask_parent(caller).await?;
                let name = name(&sessions.find(caller).await?);
                let text = format!(
                    "Message from Boughs:\n\n{name} asks you:\n\n{}\n\n\
                     Answer with send_message. If only the user can decide, ask them first.",
                    cut(question)
                );
                sessions.post(
                    parent,
                    Mail {
                        text,
                        request: None,
                    },
                );
                Ok(json!(
                    "Asked. End your turn now: the answer comes as a message."
                ))
            }
            ToolCall::ReportDone { outcome, report } => {
                sessions.report(caller, outcome, &report).await?;
                Ok(json!(
                    "Reported. End your turn now. If there is more to do, you get a message."
                ))
            }
        }
    }

    /// Wakes the session that started this one.
    async fn tell(&self, id: SessionId, news: News) -> Result<(), AppError> {
        let session = self.sessions.find(id).await?;
        let Some(parent) = session.parent_id else {
            return Ok(());
        };
        let request = match news {
            News::NeedsUser { number, .. } => Some((id, number)),
            _ => None,
        };
        let mut text = format!("Message from Boughs:\n\n{}", in_words(&session, &news));
        if news == News::Reported && session.outcome == Some(Outcome::Succeeded) {
            let tasks = self.tasks_of(parent).await?;
            let ready: Vec<_> = tasks
                .iter()
                .filter(|(_, status)| *status == TaskStatus::Ready)
                .map(|(task, _)| format!("- task {}: {}", task.id, first_line(&task.prompt)))
                .collect();
            if !ready.is_empty() {
                text += "\n\nReady to start with create_session, after you merge what they \
                         depend on:\n";
                text += &ready.join("\n");
            }
        }
        self.sessions.post(parent, Mail { text, request });
        Ok(())
    }

    async fn plan(
        &self,
        owner: SessionId,
        prompt: &str,
        depends_on: &[TaskId],
    ) -> Result<Value, AppError> {
        if prompt.is_empty() {
            return Err(refused("The text is empty."));
        }
        for id in depends_on {
            self.task(owner, *id).await?;
        }
        let id = self.tasks.insert(owner, prompt, depends_on).await?;
        Ok(describe_task(&self.task(owner, id).await?))
    }

    async fn start_task(&self, owner: SessionId, id: TaskId) -> Result<SessionId, AppError> {
        let (task, status) = self.task(owner, id).await?;
        match status {
            TaskStatus::Ready | TaskStatus::Failed | TaskStatus::Stopped => {}
            _ => {
                return Err(AppError::Refused(format!(
                    "Task {id} cannot start: it is {}.",
                    status.as_str()
                )));
            }
        }
        let session = self.sessions.create_child(owner, task.prompt).await?;
        self.tasks.set_session(id, session).await?;
        Ok(session)
    }

    async fn task(&self, owner: SessionId, id: TaskId) -> Result<(Task, TaskStatus), AppError> {
        let tasks = self.tasks_of(owner).await?;
        let task = tasks.into_iter().find(|(task, _)| task.id == id);
        task.ok_or_else(|| AppError::Refused(format!("There is no task {id} in your plan.")))
    }

    async fn tasks_of(&self, owner: SessionId) -> Result<Vec<(Task, TaskStatus)>, AppError> {
        let tasks = self.tasks.list(owner).await?;
        if tasks.is_empty() {
            return Ok(Vec::new());
        }
        let children = self.sessions.children(owner).await?;
        let statuses = task_statuses(&tasks, |id| {
            // The user may have taken it off the list.
            let child = children.iter().find(|child| child.session.id == id);
            child.map_or(TaskStatus::Stopped, |child| of_session(&child.session))
        });
        Ok(tasks.into_iter().zip(statuses).collect())
    }
}

/// How a task is, from the session that got it.
fn of_session(session: &Session) -> TaskStatus {
    match session.outcome {
        Some(Outcome::Failed) => TaskStatus::Failed,
        Some(Outcome::Succeeded) => TaskStatus::Succeeded,
        // Joined without a report.
        None if session.merged_at.is_some() => TaskStatus::Succeeded,
        None if session.status == SessionStatus::Stopped => TaskStatus::Stopped,
        None => TaskStatus::Running,
    }
}

fn in_words(session: &Session, news: &News) -> String {
    let name = name(session);
    match news {
        News::Reported => {
            let outcome = session.outcome.map_or("Unknown", Outcome::as_str);
            let report = cut(session.report.as_deref().unwrap_or_default());
            let next = if session.outcome == Some(Outcome::Succeeded) {
                "Review its branch and call merge_session, or close_session if it changed nothing. \
                 If something is missing, call send_message."
            } else {
                "Help it with send_message, end it with close_session or tell the user."
            };
            format!(
                "{name} reported the end of its work. Outcome: {outcome}.\n\n{report}\n\n{next}"
            )
        }
        News::Quiet {
            last_message,
            background,
        } => {
            let mut text = format!("{name} ended its turn without a report.");
            if !background.is_empty() {
                text += &format!(
                    " It still runs in the background: {}. It may go on by itself when that \
                     ends, and then you will be told.",
                    background.join(", ")
                );
            }
            if let Some(message) = last_message {
                text += &format!("\n\nIts last message:\n\n{}", cut(message));
            }
            text
        }
        News::Failed { code } => {
            let code = code.as_deref().unwrap_or("unknown");
            format!(
                "The turn of {name} ended with an API error: {code}. With send_message it tries \
                 again. If it is about the account or a usage limit, tell the user instead."
            )
        }
        News::NeedsUser { request, .. } => {
            let request = request.as_deref().unwrap_or("unknown");
            format!(
                "{name} waits for the user to answer this: {request}\n\nOnly the user can allow \
                 it, and Boughs already told them. Go on with other work or end your turn. If it \
                 holds up the task, call deny_permission."
            )
        }
        News::NotStarted => format!(
            "{name} has not started yet. Claude Code may be asking something in its terminal. \
             Tell the user to open it."
        ),
        News::Ended => format!(
            "{name} ended without a report. The user may have ended it. Its branch stays, and \
             send_message opens it again. Ask the user if you are not sure."
        ),
    }
}

fn name(session: &Session) -> String {
    let title = session.title(Language::English);
    format!("\"{title}\" (session_id {})", session.id)
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

fn cut(text: &str) -> String {
    match text.char_indices().nth(MAX_CHARS) {
        Some((end, _)) => format!("{}\n[cut: read_session may have the rest]", &text[..end]),
        None => text.to_string(),
    }
}

fn refused(reason: &str) -> AppError {
    AppError::Refused(reason.to_string())
}

fn describe_task((task, status): &(Task, TaskStatus)) -> Value {
    let mut description = json!({
        "task_id": task.id,
        "title": first_line(&task.prompt),
        "status": status.as_str(),
        "depends_on": task.depends_on,
    });
    if let Some(session) = task.session_id {
        description["session_id"] = json!(session);
    }
    description
}

fn describe(overview: &SessionOverview) -> Value {
    let session = &overview.session;
    let mut description = json!({
        "session_id": session.id,
        "title": session.title(Language::English),
        "status": session.status.as_str(),
    });
    if let Some(outcome) = session.outcome {
        description["outcome"] = outcome.as_str().into();
    }
    if session.merged_at.is_some() {
        description["merged"] = true.into();
    }
    if let Some(worktree) = &session.worktree {
        description["branch"] = worktree.branch.as_str().into();
        description["folder"] = worktree.path.as_str().into();
    }
    if let Some(activity) = &overview.activity {
        let detail = activity.detail.as_deref().unwrap_or_default();
        description["activity"] = format!("{} {detail}", activity.tool).trim_end().into();
    }
    if !overview.background.is_empty() {
        description["in_background"] = json!(overview.background);
    }
    if session.status == SessionStatus::Failed {
        description["failure"] = overview.failure.as_deref().into();
    }
    description
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{agent::AgentKind, worktree::Worktree};

    #[test]
    fn tells_what_happened_and_what_to_do() {
        let worktree = Worktree {
            path: "/w".into(),
            branch: "fix".into(),
            base_branch: "main".into(),
        };
        let prompt = Some("Fix it\nAll of it".to_string());
        let mut session = Session::new(AgentKind::Claude, prompt, "/r".into(), worktree);
        let quiet = News::Quiet {
            last_message: Some("Tests are running.".into()),
            background: vec!["npm test".into()],
        };
        let text = in_words(&session, &quiet);
        assert!(text.starts_with(&format!("\"Fix it\" (session_id {})", session.id)));
        assert!(text.contains("in the background: npm test."), "{text}");
        assert!(text.ends_with("Tests are running."), "{text}");

        session.outcome = Some(Outcome::Succeeded);
        session.report = Some("é".repeat(MAX_CHARS + 1));
        let text = in_words(&session, &News::Reported);
        assert!(text.contains("Outcome: Succeeded."), "{text}");
        assert!(text.contains("[cut:") && text.contains("merge_session"));
        assert_eq!(of_session(&session), TaskStatus::Succeeded);
        session.outcome = None;
        assert_eq!(of_session(&session), TaskStatus::Running);
    }
}
