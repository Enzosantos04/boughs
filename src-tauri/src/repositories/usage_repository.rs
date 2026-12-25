use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqlitePool};

use crate::{
    domain::{
        agent::AgentKind,
        usage::{Usage, UsageWindow},
    },
    error::AppError,
};

#[derive(Clone)]
pub struct UsageRepository {
    pool: SqlitePool,
}

#[derive(FromRow)]
struct UsageRow {
    minutes: u32,
    used_percent: f64,
    resets_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl UsageRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Replaces what was known about the same limit.
    pub async fn save(&self, agent: AgentKind, usage: Usage) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO usage (agent, minutes, used_percent, resets_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (agent, minutes) DO UPDATE SET
                used_percent = excluded.used_percent,
                resets_at = excluded.resets_at,
                updated_at = excluded.updated_at",
        )
        .bind(agent.as_str())
        .bind(usage.window.minutes)
        .bind(usage.window.used_percent)
        .bind(usage.window.resets_at)
        .bind(usage.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Shortest limit first.
    pub async fn list(&self, agent: AgentKind) -> Result<Vec<Usage>, AppError> {
        let rows: Vec<UsageRow> = sqlx::query_as(
            "SELECT minutes, used_percent, resets_at, updated_at
             FROM usage WHERE agent = ?1 ORDER BY minutes",
        )
        .bind(agent.as_str())
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }
}

impl From<UsageRow> for Usage {
    fn from(row: UsageRow) -> Self {
        Self {
            window: UsageWindow {
                minutes: row.minutes,
                used_percent: row.used_percent,
                resets_at: row.resets_at,
            },
            updated_at: row.updated_at,
        }
    }
}
