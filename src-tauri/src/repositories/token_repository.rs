use std::collections::HashMap;

use chrono::NaiveDate;
use sqlx::{FromRow, SqlitePool};

use crate::{
    domain::{
        agent::AgentKind,
        prices,
        tokens::{Response, TokenGroup, Tokens},
    },
    error::AppError,
    infra::token_files::Progress,
};

#[derive(Clone)]
pub struct TokenRepository {
    pool: SqlitePool,
}

#[derive(FromRow)]
struct FileRow {
    agent: String,
    name: String,
    position: i64,
    conversation: String,
    folder: String,
    model: String,
}

#[derive(FromRow)]
struct GroupRow {
    agent: String,
    conversation: String,
    folder: String,
    day: NaiveDate,
    model: String,
    is_fast: bool,
    is_long: bool,
    input: i64,
    cache_write: i64,
    cache_write_long: i64,
    cache_read: i64,
    output: i64,
}

impl TokenRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// How far each file was read, by agent and name.
    pub async fn progress(&self) -> Result<HashMap<(AgentKind, String), Progress>, AppError> {
        sqlx::query_as::<_, FileRow>(
            "SELECT agent, name, position, conversation, folder, model FROM token_files",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            let progress = Progress {
                position: row.position.cast_unsigned(),
                conversation: row.conversation,
                folder: row.folder,
                model: row.model,
            };
            Ok(((agent(&row.agent)?, row.name), progress))
        })
        .collect()
    }

    /// Both or nothing, so that no response is lost. One that is already there
    /// stays with the file where it was first.
    pub async fn save(
        &self,
        agent: AgentKind,
        name: &str,
        progress: &Progress,
        responses: &[Response],
    ) -> Result<(), AppError> {
        let mut transaction = self.pool.begin().await?;
        let file: i64 = sqlx::query_scalar(
            "INSERT INTO token_files (agent, name, position, conversation, folder, model)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (agent, name) DO UPDATE SET
                position = excluded.position,
                conversation = excluded.conversation,
                folder = excluded.folder,
                model = excluded.model
             RETURNING id",
        )
        .bind(agent.as_str())
        .bind(name)
        .bind(progress.position.cast_signed())
        .bind(&progress.conversation)
        .bind(&progress.folder)
        .bind(&progress.model)
        .fetch_one(&mut *transaction)
        .await?;
        for Response {
            id,
            at,
            model,
            is_fast,
            tokens,
        } in responses
        {
            sqlx::query(
                "INSERT INTO responses
                    (agent, id, file, at, model, is_fast, is_long,
                     input, cache_write, cache_write_long, cache_read, output)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT (agent, id) DO UPDATE SET output = excluded.output
                 WHERE excluded.output > output",
            )
            .bind(agent.as_str())
            .bind(id)
            .bind(file)
            .bind(at.timestamp())
            .bind(model)
            .bind(is_fast)
            .bind(prices::is_long(model, tokens.prompt()))
            .bind(tokens.input)
            .bind(tokens.cache_write)
            .bind(tokens.cache_write_long)
            .bind(tokens.cache_read)
            .bind(tokens.output)
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// From a day on, in the time zone of the computer.
    pub async fn groups(
        &self,
        agent_kind: Option<AgentKind>,
        first_day: NaiveDate,
    ) -> Result<Vec<TokenGroup>, AppError> {
        sqlx::query_as::<_, GroupRow>(
            "SELECT responses.agent, conversation, folder,
                    date(at, 'unixepoch', 'localtime') AS day, responses.model, is_fast, is_long,
                    SUM(input) AS input, SUM(cache_write) AS cache_write,
                    SUM(cache_write_long) AS cache_write_long,
                    SUM(cache_read) AS cache_read, SUM(output) AS output
             FROM responses JOIN token_files ON token_files.id = file
             WHERE (?1 IS NULL OR responses.agent = ?1)
                AND date(at, 'unixepoch', 'localtime') >= ?2
             GROUP BY 1, 2, 3, 4, 5, 6, 7",
        )
        .bind(agent_kind.map(AgentKind::as_str))
        .bind(first_day)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            Ok(TokenGroup {
                agent: agent(&row.agent)?,
                conversation: row.conversation,
                folder: row.folder,
                day: row.day,
                model: row.model,
                is_fast: row.is_fast,
                is_long: row.is_long,
                tokens: Tokens {
                    input: row.input,
                    cache_write: row.cache_write,
                    cache_write_long: row.cache_write_long,
                    cache_read: row.cache_read,
                    output: row.output,
                },
            })
        })
        .collect()
    }

    /// The agents that ever used any.
    pub async fn agents(&self) -> Result<Vec<AgentKind>, AppError> {
        sqlx::query_scalar::<_, String>("SELECT DISTINCT agent FROM responses ORDER BY agent")
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(|name| agent(name))
            .collect()
    }
}

fn agent(name: &str) -> Result<AgentKind, AppError> {
    AgentKind::parse(name).ok_or_else(|| AppError::Database("invalid value in `agent`".into()))
}
