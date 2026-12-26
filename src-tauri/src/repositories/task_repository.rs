use sqlx::{FromRow, SqlitePool};

use crate::{
    domain::{
        orchestration::{Task, TaskId},
        session::SessionId,
    },
    error::AppError,
};

#[derive(Clone)]
pub struct TaskRepository {
    pool: SqlitePool,
}

#[derive(FromRow)]
struct TaskRow {
    id: TaskId,
    prompt: String,
    depends_on: String,
    session_id: Option<String>,
}

impl TaskRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn insert(
        &self,
        owner: SessionId,
        prompt: &str,
        depends_on: &[TaskId],
    ) -> Result<TaskId, AppError> {
        let depends_on = serde_json::to_string(depends_on)
            .map_err(|error| AppError::Database(error.to_string()))?;
        let result =
            sqlx::query("INSERT INTO tasks (owner_id, prompt, depends_on) VALUES (?1, ?2, ?3)")
                .bind(owner.to_string())
                .bind(prompt)
                .bind(depends_on)
                .execute(&self.pool)
                .await?;
        Ok(result.last_insert_rowid())
    }

    /// The tasks of a session, oldest first.
    pub async fn list(&self, owner: SessionId) -> Result<Vec<Task>, AppError> {
        let rows: Vec<TaskRow> = sqlx::query_as(
            "SELECT id, prompt, depends_on, session_id FROM tasks WHERE owner_id = ?1 ORDER BY id",
        )
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(Task::try_from).collect()
    }

    pub async fn set_session(&self, id: TaskId, session: SessionId) -> Result<(), AppError> {
        sqlx::query("UPDATE tasks SET session_id = ?2 WHERE id = ?1")
            .bind(id)
            .bind(session.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete(&self, id: TaskId) -> Result<(), AppError> {
        sqlx::query("DELETE FROM tasks WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

impl TryFrom<TaskRow> for Task {
    type Error = AppError;

    fn try_from(row: TaskRow) -> Result<Self, AppError> {
        let invalid = |column: &str| AppError::Database(format!("invalid value in `{column}`"));
        Ok(Self {
            id: row.id,
            prompt: row.prompt,
            depends_on: serde_json::from_str(&row.depends_on).map_err(|_| invalid("depends_on"))?,
            session_id: row
                .session_id
                .map(|id| id.parse().map_err(|_| invalid("session_id")))
                .transpose()?,
        })
    }
}
