//! Receives what Claude Code sends through its HTTP hooks and status line, and
//! what a session asks through the tools of Boughs. It only listens on this
//! computer, and each session has its own token.

use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::{
        HeaderMap, StatusCode,
        header::{AUTHORIZATION, CONTENT_TYPE},
    },
    response::{IntoResponse, Response},
    routing::post,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::{
    net::TcpListener,
    sync::{mpsc, oneshot},
    task::spawn_blocking,
};
use uuid::Uuid;

use crate::{
    domain::{
        hook::{HookEvent, HookNotice, SessionReport, ToolUse},
        orchestration::{ToolAccess, ToolRequest},
        session::SessionId,
        usage,
    },
    error::AppError,
    infra::{
        claude,
        mcp::{self, Message},
    },
};

const REPORT_QUEUE: usize = 256;
const CALL_QUEUE: usize = 16;
/// Notices carry the whole output of a tool, such as a large file.
const BODY_LIMIT: usize = 64 * 1024 * 1024;

/// For the agent.
const REPORT_REMINDER: &str = "\
You have not called report_done, and the session that started this one waits for it. If your work \
has ended, call it now. If you need something from that session, call ask_orchestrator. If the \
user is talking to you or you are waiting for something, just end your turn again.";

/// For the agent.
const SESSION_INSTEAD: &str = "\
In Boughs, a subagent that does work is a session of its own, which the user can open. This is not \
an error: call create_session of the boughs tools now, once for each subagent, with the same \
prompt. Each one works in its own worktree, so use paths relative to it, not to your folder. If \
you only need to search or read, use the Explore subagent or do it yourself.";

type Sessions = Arc<Mutex<HashMap<SessionId, Access>>>;
/// What a session that another one started asks the user, and where to deny it.
type Requests = Arc<Mutex<Vec<(ToolUse, oneshot::Sender<String>)>>>;
type Reports = mpsc::Receiver<(SessionId, SessionReport)>;

#[derive(Clone)]
struct Access {
    token: String,
    /// `None` if the session does not get the tools of Boughs.
    tools: Option<Arc<ToolAccess>>,
    requests: Requests,
}

#[derive(Clone)]
struct Inbox {
    sessions: Sessions,
    reports: mpsc::Sender<(SessionId, SessionReport)>,
    calls: mpsc::Sender<ToolRequest>,
}

/// Where one session sends its reports.
#[derive(Debug, Clone)]
pub struct HookEndpoint {
    pub url: String,
    /// For the data of the status line.
    pub status_url: String,
    /// `None` if the session does not get the tools of Boughs.
    pub tools_url: Option<String>,
    pub token: String,
}

pub struct HookServer {
    address: SocketAddr,
    sessions: Sessions,
}

impl HookServer {
    /// Must be called from within a tokio runtime.
    pub async fn start() -> Result<(Self, Reports, mpsc::Receiver<ToolRequest>), AppError> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .map_err(server_error)?;
        let address = listener.local_addr().map_err(server_error)?;
        let sessions = Sessions::default();
        let (reports, reports_rx) = mpsc::channel(REPORT_QUEUE);
        let (calls, calls_rx) = mpsc::channel(CALL_QUEUE);
        let router = Router::new()
            .route("/sessions/{id}", post(receive_notice))
            .route("/sessions/{id}/status", post(receive_status))
            .route("/sessions/{id}/tools", post(receive_call))
            .layer(DefaultBodyLimit::max(BODY_LIMIT))
            .with_state(Inbox {
                sessions: sessions.clone(),
                reports,
                calls,
            });
        tokio::spawn(async move { axum::serve(listener, router).await });
        Ok((Self { address, sessions }, reports_rx, calls_rx))
    }

    pub fn open(&self, id: SessionId, tools: Option<ToolAccess>) -> HookEndpoint {
        let token = Uuid::new_v4().to_string();
        let has_tools = tools.is_some();
        let access = Access {
            token: token.clone(),
            tools: tools.map(Arc::new),
            requests: Requests::default(),
        };
        lock(&self.sessions).insert(id, access);
        let url = format!("http://{}/sessions/{id}", self.address);
        HookEndpoint {
            status_url: format!("{url}/status"),
            tools_url: has_tools.then(|| format!("{url}/tools")),
            url,
            token,
        }
    }

    /// Denies what a session asks the user, with a reason for the agent. Returns
    /// `false` if it does not ask that anymore.
    pub fn deny(&self, id: SessionId, tool: &ToolUse, reason: String) -> bool {
        let Some(requests) = lock(&self.sessions)
            .get(&id)
            .map(|access| access.requests.clone())
        else {
            return false;
        };
        let mut requests = lock(&requests);
        // The closed ones already have an answer from the user.
        let asked = requests
            .iter()
            .position(|(asked, reply)| asked == tool && !reply.is_closed());
        asked.is_some_and(|index| requests.remove(index).1.send(reason).is_ok())
    }

    pub fn close(&self, id: SessionId) {
        lock(&self.sessions).remove(&id);
    }
}

#[derive(Deserialize)]
struct Payload {
    hook_event_name: String,
    session_id: Uuid,
    agent_id: Option<String>,
    #[serde(default)]
    agent_type: String,
    #[serde(default)]
    tool_name: String,
    #[serde(default)]
    tool_input: Value,
    #[serde(default)]
    tool_response: Value,
    #[serde(default)]
    error: String,
    last_assistant_message: Option<String>,
    #[serde(default)]
    background_tasks: Value,
}

impl Payload {
    fn tool(&self) -> ToolUse {
        ToolUse {
            name: self.tool_name.clone(),
            input: self.tool_input.clone(),
        }
    }
}

/// Claude Code waits for the response, so it goes out as soon as the notice is queued.
async fn receive_notice(
    State(inbox): State<Inbox>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some((id, access)) = authorize(&inbox.sessions, &id, &headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Ok(payload) = serde_json::from_slice::<Payload>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if payload.hook_event_name == "PreToolUse"
        && access
            .tools
            .as_ref()
            .is_some_and(|tools| tools.starts_others)
        && payload.tool().starts_worker()
    {
        // It does not run, so there is nothing to tell.
        return json_response(&json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": SESSION_INSTEAD,
            }
        }));
    }
    let forgot = payload.hook_event_name == "Stop"
        && running(&payload.background_tasks).is_empty()
        && access
            .tools
            .as_ref()
            .is_some_and(|tools| tools.reminder.take());
    if forgot {
        // Its turn goes on, so there is nothing to tell yet.
        return json_response(&json!({ "decision": "block", "reason": REPORT_REMINDER }));
    }
    let tool = (payload.hook_event_name == "PreToolUse").then(|| payload.tool_name.clone());
    let denial = match &access.tools {
        Some(tools) if tools.is_child && payload.hook_event_name == "PermissionRequest" => {
            let (reply, denial) = oneshot::channel();
            let tool = payload.tool();
            let mut requests = lock(&access.requests);
            requests.retain(|(_, reply)| !reply.is_closed());
            requests.push((tool, reply));
            Some(denial)
        }
        _ => None,
    };
    if let Some(notice) = notice(payload) {
        let report = (id, SessionReport::Notice(notice));
        let _ = inbox.reports.send(report).await;
    }
    if let Some(denial) = denial {
        // Claude Code gives up when the user answers first, and this stops here.
        return match denial.await {
            Ok(reason) => json_response(&json!({
                "hookSpecificOutput": {
                    "hookEventName": "PermissionRequest",
                    "decision": { "behavior": "deny", "message": reason },
                }
            })),
            Err(_) => StatusCode::OK.into_response(),
        };
    }
    if let (Some(tool), Some(access)) = (tool, access.tools)
        && let Ok(Some(reason)) =
            spawn_blocking(move || claude::ask_reason(&tool, &access.settings_files)).await
    {
        return json_response(&json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "ask",
                "permissionDecisionReason": reason,
            }
        }));
    }
    StatusCode::OK.into_response()
}

/// A message of the Model Context Protocol. The answer to a call may take long.
async fn receive_call(
    State(inbox): State<Inbox>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let authorized = authorize(&inbox.sessions, &id, &headers);
    let (caller, tools) = match authorized.map(|(id, access)| (id, access.tools)) {
        Some((id, Some(tools))) => (id, tools),
        _ => return StatusCode::UNAUTHORIZED.into_response(),
    };
    match mcp::read(&body, &tools) {
        Some(Message::Call { id, call }) => {
            let (reply, result) = oneshot::channel();
            let request = ToolRequest {
                caller,
                call,
                reply,
            };
            let _ = inbox.calls.send(request).await;
            let result = result
                .await
                .unwrap_or_else(|_| Err("Boughs is closing.".to_string()));
            json_response(&mcp::answer(&id, result))
        }
        Some(Message::Answered(answer)) => json_response(&answer),
        Some(Message::Notification) => StatusCode::ACCEPTED.into_response(),
        None => StatusCode::BAD_REQUEST.into_response(),
    }
}

fn json_response(body: &Value) -> Response {
    ([(CONTENT_TYPE, "application/json")], body.to_string()).into_response()
}

async fn receive_status(
    State(inbox): State<Inbox>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    let Some((id, _)) = authorize(&inbox.sessions, &id, &headers) else {
        return StatusCode::UNAUTHORIZED;
    };
    let Ok(status) = serde_json::from_slice(&body) else {
        return StatusCode::BAD_REQUEST;
    };
    let windows = usage::from_claude(&status);
    if !windows.is_empty() {
        let report = (id, SessionReport::Usage(windows));
        let _ = inbox.reports.send(report).await;
    }
    StatusCode::OK
}

/// The session, if the request has its token.
fn authorize(sessions: &Sessions, id: &str, headers: &HeaderMap) -> Option<(SessionId, Access)> {
    let id = id.parse().ok()?;
    let sent = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))?;
    let access = lock(sessions).get(&id)?.clone();
    (sent == access.token).then_some((id, access))
}

fn notice(payload: Payload) -> Option<HookNotice> {
    let tool = ToolUse {
        name: payload.tool_name,
        input: payload.tool_input,
    };
    let event = match payload.hook_event_name.as_str() {
        "UserPromptSubmit" => HookEvent::PromptSubmitted,
        "PreToolUse" => HookEvent::ToolStarted(tool),
        "PermissionRequest" => HookEvent::PermissionRequested(tool),
        "PostToolUse" | "PostToolUseFailure" => match payload.tool_response["agentId"].as_str() {
            Some(id) if tool.starts_subagent() => HookEvent::SubagentLaunched {
                tool,
                id: id.to_string(),
                in_background: payload.tool_response["status"] == "async_launched",
            },
            _ => HookEvent::ToolFinished(tool),
        },
        "SubagentStart" => HookEvent::SubagentStarted {
            kind: payload.agent_type,
        },
        "SubagentStop" => HookEvent::SubagentFinished,
        "Stop" => HookEvent::TurnFinished {
            message: payload.last_assistant_message,
            background: running(&payload.background_tasks),
            subagents: running_subagents(&payload.background_tasks),
        },
        "StopFailure" => HookEvent::TurnFailed {
            reason: payload.error,
        },
        "Interrupt" => HookEvent::Interrupted,
        _ => return None,
    };
    Some(HookNotice {
        conversation_id: payload.session_id,
        agent_id: payload.agent_id,
        event,
    })
}

/// Shells and subagents that go on after the turn, in words.
fn running(tasks: &Value) -> Vec<String> {
    running_tasks(tasks)
        .map(|task| {
            let words = ["description", "command", "type"]
                .iter()
                .find_map(|field| task[field].as_str());
            words.unwrap_or("a task").to_string()
        })
        .collect()
}

fn running_subagents(tasks: &Value) -> Vec<String> {
    running_tasks(tasks)
        .filter_map(|task| task["id"].as_str().map(str::to_string))
        .collect()
}

fn running_tasks(tasks: &Value) -> impl Iterator<Item = &Value> {
    let tasks = tasks.as_array().into_iter().flatten();
    tasks.filter(|task| task["status"] == "running")
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn server_error(error: std::io::Error) -> AppError {
    AppError::Internal(format!("could not start the hook server: {error}"))
}
