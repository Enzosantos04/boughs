use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

use crate::{domain::project, error::AppError};

#[derive(Clone)]
pub struct ProjectRepository {
    pool: SqlitePool,
}

impl ProjectRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Path of each project and when it was last opened, in the order of the
    /// user, without the removed ones.
    pub async fn list(&self) -> Result<Vec<(String, DateTime<Utc>)>, AppError> {
        let projects = sqlx::query_as(
            "SELECT path, opened_at FROM projects WHERE removed_at IS NULL
             ORDER BY position, opened_at DESC, path",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(projects)
    }

    /// A new project goes to the top, and so does one that had been removed.
    /// The others stay where they are.
    pub async fn mark_opened(&self, path: &str, at: DateTime<Utc>) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO projects (path, opened_at, position)
             VALUES (?1, ?2, (SELECT COALESCE(MIN(position), 0) - 1 FROM projects))
             ON CONFLICT (path) DO UPDATE SET
                opened_at = excluded.opened_at,
                position = CASE WHEN projects.removed_at IS NULL
                    THEN projects.position ELSE excluded.position END,
                removed_at = NULL",
        )
        .bind(path)
        .bind(at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn is_listed(&self, path: &str) -> Result<bool, AppError> {
        let found = sqlx::query("SELECT 1 FROM projects WHERE path = ?1 AND removed_at IS NULL")
            .bind(path)
            .fetch_optional(&self.pool)
            .await?;
        Ok(found.is_some())
    }

    /// Saves the order that the user chose. The removed projects keep their
    /// places among the others, to go back to them.
    pub async fn reorder(&self, chosen: &[String]) -> Result<(), AppError> {
        // Takes the write lock before reading, so that nothing changes in between.
        let mut transaction = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let projects: Vec<(String, bool)> = sqlx::query_as(
            "SELECT path, removed_at IS NULL FROM projects
             ORDER BY position, opened_at DESC, path",
        )
        .fetch_all(&mut *transaction)
        .await?;
        for (position, path) in (0_i64..).zip(project::reorder(&projects, chosen)) {
            sqlx::query("UPDATE projects SET position = ?2 WHERE path = ?1")
                .bind(path)
                .bind(position)
                .execute(&mut *transaction)
                .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Takes the project off the list, but keeps it to be restored. Returns
    /// `false` if it was not there.
    pub async fn remove(&self, path: &str, at: DateTime<Utc>) -> Result<bool, AppError> {
        let result = sqlx::query(
            "UPDATE projects SET removed_at = ?2 WHERE path = ?1 AND removed_at IS NULL",
        )
        .bind(path)
        .bind(at)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }

    /// Puts it back where it was. Returns `false` if it was not removed.
    pub async fn restore(&self, path: &str) -> Result<bool, AppError> {
        let result = sqlx::query(
            "UPDATE projects SET removed_at = NULL WHERE path = ?1 AND removed_at IS NOT NULL",
        )
        .bind(path)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }
}
