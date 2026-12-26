use sqlx::SqlitePool;

use crate::{domain::theme::Theme, error::AppError};

#[derive(Clone)]
pub struct ThemeRepository {
    pool: SqlitePool,
}

impl ThemeRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Leaves out what another version of the app saved and this one cannot read.
    pub async fn list(&self) -> Result<Vec<Theme>, AppError> {
        let values: Vec<String> = sqlx::query_scalar("SELECT value FROM themes ORDER BY id")
            .fetch_all(&self.pool)
            .await?;
        Ok(values
            .iter()
            .filter_map(|value| serde_json::from_str(value).ok())
            .collect())
    }

    /// Creates it, or replaces the one with the same ID.
    pub async fn save(&self, theme: &Theme) -> Result<(), AppError> {
        let value =
            serde_json::to_string(theme).map_err(|error| AppError::Database(error.to_string()))?;
        sqlx::query(
            "INSERT INTO themes (id, value) VALUES (?1, ?2)
             ON CONFLICT (id) DO UPDATE SET value = excluded.value",
        )
        .bind(&theme.id)
        .bind(value)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete(&self, id: &str) -> Result<(), AppError> {
        sqlx::query("DELETE FROM themes WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
