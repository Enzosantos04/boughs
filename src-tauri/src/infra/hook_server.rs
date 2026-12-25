//! Receives the notices Claude Code sends through its HTTP hooks. It only
//! listens on this computer, and each session has its own token.

use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    routing::post,
};
use serde::Deserialize;
use serde_json::Value;
use tokio::{net::TcpListener, sync::mpsc};
use uuid::Uuid;

use crate::{
    domain::{
        hook::{HookEvent, HookNotice, ToolUse},
        session::SessionId,
    },
    error::AppError,
};

const NOTICE_QUEUE: usize = 256;
/// Notices carry the whole output of a tool, such as a large file.
const BODY_LIMIT: usize = 64 * 1024 * 1024;

type Tokens = Arc<Mutex<HashMap<SessionId, String>>>;
type Notices = mpsc::Sender<(SessionId, HookNotice)>;

/// Where one session sends its notices.
#[derive(Debug, Clone)]
pub struct HookEndpoint {
    pub url: String,
    pub token: String,
}

pub struct HookServer {
    address: SocketAddr,
    tokens: Tokens,
}

impl HookServer {
    /// Must be called from within a tokio runtime.
    pub async fn start() -> Result<(Self, mpsc::Receiver<(SessionId, HookNotice)>), AppError> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .map_err(server_error)?;
        let address = listener.local_addr().map_err(server_error)?;
        let tokens = Tokens::default();
        let (notices_tx, notices_rx) = mpsc::channel(NOTICE_QUEUE);
        let router = Router::new()
            .route("/sessions/{id}", post(receive))
            .layer(DefaultBodyLimit::max(BODY_LIMIT))
            .with_state((tokens.clone(), notices_tx));
        tokio::spawn(async move { axum::serve(listener, router).await });
        Ok((Self { address, tokens }, notices_rx))
    }

    pub fn open(&self, id: SessionId) -> HookEndpoint {
        let token = Uuid::new_v4().to_string();
        lock(&self.tokens).insert(id, token.clone());
        HookEndpoint {
            url: format!("http://{}/sessions/{id}", self.address),
            token,
        }
    }

    pub fn close(&self, id: SessionId) {
        lock(&self.tokens).remove(&id);
    }
}

#[derive(Deserialize)]
struct Payload {
    hook_event_name: String,
    session_id: Uuid,
    agent_id: Option<String>,
    #[serde(default)]
    tool_name: String,
    #[serde(default)]
    tool_input: Value,
    #[serde(default)]
    error: String,
}

/// Claude Code waits for the response, so it goes out as soon as the notice is queued.
async fn receive(
    State((tokens, notices)): State<(Tokens, Notices)>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    let Some(id) = id
        .parse()
        .ok()
        .filter(|id| authorized(&tokens, id, &headers))
    else {
        return StatusCode::UNAUTHORIZED;
    };
    let Ok(payload) = serde_json::from_slice(&body) else {
        return StatusCode::BAD_REQUEST;
    };
    if let Some(notice) = notice(payload) {
        let _ = notices.send((id, notice)).await;
    }
    StatusCode::OK
}

fn authorized(tokens: &Tokens, id: &SessionId, headers: &HeaderMap) -> bool {
    let sent = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    sent.is_some() && sent == lock(tokens).get(id).map(String::as_str)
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
        "PostToolUse" | "PostToolUseFailure" => HookEvent::ToolFinished(tool),
        "Stop" => HookEvent::TurnFinished,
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

fn lock(tokens: &Tokens) -> MutexGuard<'_, HashMap<SessionId, String>> {
    tokens.lock().unwrap_or_else(PoisonError::into_inner)
}

fn server_error(error: std::io::Error) -> AppError {
    AppError::Internal(format!("could not start the hook server: {error}"))
}
