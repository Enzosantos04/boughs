use sqlx::SqlitePool;

use crate::{domain::settings::Settings, error::AppError};

#[derive(Clone)]
pub struct SettingsRepository {
    pool: SqlitePool,
}

impl SettingsRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// `None` if the user never changed them, or if another version of the app
    /// saved something this one cannot read.
    pub async fn find(&self) -> Result<Option<Settings>, AppError> {
        let value: Option<String> = sqlx::query_scalar("SELECT value FROM settings")
            .fetch_optional(&self.pool)
            .await?;
        Ok(value.and_then(|value| serde_json::from_str(&value).ok()))
    }

    pub async fn save(&self, settings: &Settings) -> Result<(), AppError> {
        let value = serde_json::to_string(settings)
            .map_err(|error| AppError::Database(error.to_string()))?;
        sqlx::query(
            "INSERT INTO settings (id, value) VALUES (1, ?1)
             ON CONFLICT (id) DO UPDATE SET value = excluded.value",
        )
        .bind(value)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
