use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqlitePool};
use uuid::Uuid;

use crate::{
    domain::{
        agent::AgentKind,
        session::{Outcome, Session, SessionId, SessionStatus, StatusChange},
        tokens::SessionTotals,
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
    merged_at: Option<DateTime<Utc>>,
    parent_id: Option<String>,
    outcome: Option<String>,
    report: Option<String>,
    place: u32,
}

#[derive(FromRow)]
struct StatusChangeRow {
    session_id: String,
    status: String,
    changed_at: DateTime<Utc>,
}

impl SessionRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// The project is the same, with its path written in another way.
    pub async fn move_project(&self, from: &str, to: &str) -> Result<(), AppError> {
        let mut transaction = self.pool.begin().await?;
        for statement in [
            "UPDATE sessions SET repo_path = ?2 WHERE repo_path = ?1",
            "UPDATE OR REPLACE projects SET path = ?2 WHERE path = ?1",
        ] {
            sqlx::query(statement)
                .bind(from)
                .bind(to)
                .execute(&mut *transaction)
                .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// It goes after the others of the project, and the removed ones count too.
    pub async fn insert(&self, session: &Session) -> Result<(), AppError> {
        let worktree = session.worktree.as_ref();
        let mut transaction = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO sessions
                (id, agent, claude_session_id, repo_path, status, created_at, updated_at,
                 worktree_path, branch, base_branch, prompt, parent_id, place)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                 (SELECT COALESCE(MAX(place) + 1, 0) FROM sessions WHERE repo_path = ?4))",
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
        .bind(session.parent_id.map(|id| id.to_string()))
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO status_changes (session_id, status, changed_at) VALUES (?1, ?2, ?3)",
        )
        .bind(session.id.to_string())
        .bind(session.status.as_str())
        .bind(session.created_at)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Newest first, without the removed ones.
    pub async fn list(&self) -> Result<Vec<Session>, AppError> {
        sqlx::query_as::<_, SessionRow>(
            "SELECT id, agent, claude_session_id, repo_path, worktree_path, branch, base_branch,
                    prompt, status, created_at, updated_at, merged_at, parent_id,
                    outcome, report, place
             FROM sessions WHERE removed_at IS NULL ORDER BY created_at DESC, rowid DESC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(Session::try_from)
        .collect()
    }

    /// Every session that got a worktree, even the removed ones.
    pub async fn with_worktree(&self) -> Result<Vec<Session>, AppError> {
        sqlx::query_as::<_, SessionRow>(
            "SELECT id, agent, claude_session_id, repo_path, worktree_path, branch, base_branch,
                    prompt, status, created_at, updated_at, merged_at, parent_id,
                    outcome, report, place
             FROM sessions WHERE worktree_path IS NOT NULL",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(Session::try_from)
        .collect()
    }

    /// `None` if it does not exist or was removed.
    pub async fn find(&self, id: SessionId) -> Result<Option<Session>, AppError> {
        sqlx::query_as::<_, SessionRow>(
            "SELECT id, agent, claude_session_id, repo_path, worktree_path, branch, base_branch,
                    prompt, status, created_at, updated_at, merged_at, parent_id,
                    outcome, report, place
             FROM sessions WHERE id = ?1 AND removed_at IS NULL",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?
        .map(Session::try_from)
        .transpose()
    }

    /// Of every session, even the removed ones.
    pub async fn totals(&self) -> Result<SessionTotals, AppError> {
        let (sessions, merged, since) =
            sqlx::query_as("SELECT COUNT(*), COUNT(merged_at), MIN(created_at) FROM sessions")
                .fetch_one(&self.pool)
                .await?;
        // One that is at work now has no next change.
        let worked_seconds = sqlx::query_scalar(
            "SELECT CAST(COALESCE(SUM(MAX(0, julianday(until) - julianday(changed_at))), 0)
                    * 86400 AS INTEGER)
             FROM (SELECT status, changed_at,
                          LEAD(changed_at, 1, ?1) OVER (PARTITION BY session_id ORDER BY id) AS until
                   FROM status_changes)
             WHERE status = 'Working'",
        )
        .bind(Utc::now())
        .fetch_one(&self.pool)
        .await?;
        Ok(SessionTotals {
            sessions,
            worked_seconds,
            merged,
            since,
        })
    }

    /// Whether the session was ever in this status.
    pub async fn has_been(&self, id: SessionId, status: SessionStatus) -> Result<bool, AppError> {
        let found = sqlx::query(
            "SELECT 1 FROM status_changes WHERE session_id = ?1 AND status = ?2 LIMIT 1",
        )
        .bind(id.to_string())
        .bind(status.as_str())
        .fetch_optional(&self.pool)
        .await?;
        Ok(found.is_some())
    }

    /// Status history of every session, oldest first.
    pub async fn status_changes(&self) -> Result<HashMap<SessionId, Vec<StatusChange>>, AppError> {
        let rows = sqlx::query_as::<_, StatusChangeRow>(
            "SELECT session_id, status, changed_at FROM status_changes ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut changes: HashMap<_, Vec<_>> = HashMap::new();
        for row in rows {
            let id = row.session_id.parse().map_err(|_| invalid("session_id"))?;
            changes.entry(id).or_default().push(StatusChange {
                status: SessionStatus::parse(&row.status).ok_or_else(|| invalid("status"))?,
                at: row.changed_at,
            });
        }
        Ok(changes)
    }

    /// Does nothing if the session has already stopped: a late notice does not reopen it.
    /// One that was merged and has more work can be merged again.
    pub async fn change_status(&self, id: SessionId, change: StatusChange) -> Result<(), AppError> {
        self.record(
            id,
            change,
            "UPDATE sessions SET status = ?2, updated_at = ?3,
                    merged_at = CASE WHEN ?2 = 'Working' THEN NULL ELSE merged_at END
             WHERE id = ?1 AND status <> 'Stopped'",
        )
        .await
    }

    /// For a session that had stopped. If it was merged, it goes on from there.
    pub async fn reopen(&self, id: SessionId, change: StatusChange) -> Result<(), AppError> {
        self.record(
            id,
            change,
            "UPDATE sessions SET status = ?2, updated_at = ?3, merged_at = NULL
             WHERE id = ?1 AND status = 'Stopped'",
        )
        .await
    }

    /// Adds to the history only if `update` changes the session.
    async fn record(
        &self,
        id: SessionId,
        StatusChange { status, at }: StatusChange,
        update: &'static str,
    ) -> Result<(), AppError> {
        let mut transaction = self.pool.begin().await?;
        let updated = sqlx::query(update)
            .bind(id.to_string())
            .bind(status.as_str())
            .bind(at)
            .execute(&mut *transaction)
            .await?;
        if updated.rows_affected() > 0 {
            sqlx::query(
                "INSERT INTO status_changes (session_id, status, changed_at) VALUES (?1, ?2, ?3)",
            )
            .bind(id.to_string())
            .bind(status.as_str())
            .bind(at)
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    pub async fn mark_merged(&self, id: SessionId, at: DateTime<Utc>) -> Result<(), AppError> {
        sqlx::query("UPDATE sessions SET merged_at = ?2 WHERE id = ?1")
            .bind(id.to_string())
            .bind(at)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// What a session says about its work, to the one that started it. `None`
    /// when it gets more to do.
    pub async fn set_report(
        &self,
        id: SessionId,
        report: Option<(Outcome, &str)>,
    ) -> Result<(), AppError> {
        sqlx::query("UPDATE sessions SET outcome = ?2, report = ?3 WHERE id = ?1")
            .bind(id.to_string())
            .bind(report.map(|(outcome, _)| outcome.as_str()))
            .bind(report.map(|(_, text)| text))
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn change_conversation(
        &self,
        id: SessionId,
        claude_session_id: Uuid,
    ) -> Result<(), AppError> {
        sqlx::query("UPDATE sessions SET claude_session_id = ?2 WHERE id = ?1")
            .bind(id.to_string())
            .bind(claude_session_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// For when the app opens or closes: no process outlives it.
    pub async fn stop_all(&self) -> Result<(), AppError> {
        let now = Utc::now();
        let mut transaction = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO status_changes (session_id, status, changed_at)
             SELECT id, 'Stopped', ?1 FROM sessions WHERE status <> 'Stopped'",
        )
        .bind(now)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "UPDATE sessions SET status = 'Stopped', updated_at = ?1 WHERE status <> 'Stopped'",
        )
        .bind(now)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Takes the session off the list, but keeps it to be restored. Returns
    /// `false` if it was not there.
    pub async fn remove(&self, id: SessionId, at: DateTime<Utc>) -> Result<bool, AppError> {
        let result =
            sqlx::query("UPDATE sessions SET removed_at = ?2 WHERE id = ?1 AND removed_at IS NULL")
                .bind(id.to_string())
                .bind(at)
                .execute(&self.pool)
                .await?;
        Ok(result.rows_affected() > 0)
    }

    /// Returns `false` if the session was not removed.
    pub async fn restore(&self, id: SessionId) -> Result<bool, AppError> {
        let result = sqlx::query(
            "UPDATE sessions SET removed_at = NULL WHERE id = ?1 AND removed_at IS NOT NULL",
        )
        .bind(id.to_string())
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }

    /// For a session that could not be opened. Returns `false` if it did not exist.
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
            merged_at: row.merged_at,
            parent_id: row
                .parent_id
                .map(|id| id.parse().map_err(|_| invalid("parent_id")))
                .transpose()?,
            outcome: row
                .outcome
                .map(|outcome| Outcome::parse(&outcome).ok_or_else(|| invalid("outcome")))
                .transpose()?,
            report: row.report,
            place: row.place,
        })
    }
}

fn invalid(column: &str) -> AppError {
    AppError::Database(format!("invalid value in `{column}`"))
}
