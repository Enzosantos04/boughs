use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

use crate::error::AppError;

#[derive(Clone)]
pub struct ProjectRepository {
    pool: SqlitePool,
}

impl ProjectRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Path of each project and when it was last opened, most recent first.
    pub async fn list(&self) -> Result<Vec<(String, DateTime<Utc>)>, AppError> {
        let projects =
            sqlx::query_as("SELECT path, opened_at FROM projects ORDER BY opened_at DESC, path")
                .fetch_all(&self.pool)
                .await?;
        Ok(projects)
    }

    pub async fn mark_opened(&self, path: &str, at: DateTime<Utc>) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO projects (path, opened_at) VALUES (?1, ?2)
             ON CONFLICT (path) DO UPDATE SET opened_at = excluded.opened_at",
        )
        .bind(path)
        .bind(at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
