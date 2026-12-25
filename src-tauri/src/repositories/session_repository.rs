use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqlitePool};

use crate::{
    domain::{
        agent::AgentKind,
        session::{Session, SessionId, SessionStatus},
        worktree::Worktree,
    },
    error::AppError,
};

#[derive(Clone)]
pub struct SessionRepository {
    pool: SqlitePool,
}

#[derive(FromRow)]
struct SessionRow {
    id: String,
    agent: String,
    claude_session_id: String,
    prompt: Option<String>,
    repo_path: String,
    worktree_path: Option<String>,
    branch: Option<String>,
    base_branch: Option<String>,
    status: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl SessionRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn insert(&self, session: &Session) -> Result<(), AppError> {
        let worktree = session.worktree.as_ref();
        sqlx::query(
            "INSERT INTO sessions
                (id, agent, claude_session_id, repo_path, status, created_at, updated_at,
                 worktree_path, branch, base_branch, prompt)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )
        .bind(session.id.to_string())
        .bind(session.agent.as_str())
        .bind(session.claude_session_id.to_string())
        .bind(&session.repo_path)
        .bind(session.status.as_str())
        .bind(session.created_at)
        .bind(session.updated_at)
        .bind(worktree.map(|worktree| &worktree.path))
        .bind(worktree.map(|worktree| &worktree.branch))
        .bind(worktree.map(|worktree| &worktree.base_branch))
        .bind(&session.prompt)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Newest first.
    pub async fn list(&self) -> Result<Vec<Session>, AppError> {
        sqlx::query_as::<_, SessionRow>(
            "SELECT id, agent, claude_session_id, repo_path, worktree_path, branch, base_branch,
                    prompt, status, created_at, updated_at
             FROM sessions ORDER BY created_at DESC, rowid DESC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(Session::try_from)
        .collect()
    }

    pub async fn update_status(
        &self,
        id: SessionId,
        status: SessionStatus,
    ) -> Result<(), AppError> {
        sqlx::query("UPDATE sessions SET status = ?2, updated_at = ?3 WHERE id = ?1")
            .bind(id.to_string())
            .bind(status.as_str())
            .bind(Utc::now())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// For app startup: the processes of these sessions no longer exist.
    pub async fn stop_interrupted(&self) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE sessions SET status = 'Stopped', updated_at = ?1
             WHERE status IN ('Starting', 'Working', 'NeedsYou')",
        )
        .bind(Utc::now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Returns `false` if the session did not exist.
    pub async fn delete(&self, id: SessionId) -> Result<bool, AppError> {
        let result = sqlx::query("DELETE FROM sessions WHERE id = ?1")
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }
}

impl TryFrom<SessionRow> for Session {
    type Error = AppError;

    fn try_from(row: SessionRow) -> Result<Self, AppError> {
        let invalid = |column: &str| AppError::Database(format!("invalid value in `{column}`"));
        let worktree = match (row.worktree_path, row.branch, row.base_branch) {
            (Some(path), Some(branch), Some(base_branch)) => Some(Worktree {
                path,
                branch,
                base_branch,
            }),
            (None, None, None) => None,
            _ => return Err(invalid("worktree_path")),
        };
        Ok(Self {
            id: row.id.parse().map_err(|_| invalid("id"))?,
            agent: AgentKind::parse(&row.agent).ok_or_else(|| invalid("agent"))?,
            claude_session_id: row
                .claude_session_id
                .parse()
                .map_err(|_| invalid("claude_session_id"))?,
            prompt: row.prompt,
            repo_path: row.repo_path,
            worktree,
            status: SessionStatus::parse(&row.status).ok_or_else(|| invalid("status"))?,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}
