use chrono::{Days, Local};
use tokio::sync::Mutex;

use crate::{
    domain::{
        agent::AgentKind,
        tokens::{SessionTotals, TokenReport},
    },
    error::AppError,
    infra::token_files::{self, TokenFile},
    repositories::{session_repository::SessionRepository, token_repository::TokenRepository},
    services::blocking,
};

/// How many tokens the agents used on this computer, also outside Boughs.
pub struct TokenService {
    repository: TokenRepository,
    sessions: SessionRepository,
    /// One reading at a time, or two would read the same files.
    reading: Mutex<()>,
}

impl TokenService {
    pub fn new(repository: TokenRepository, sessions: SessionRepository) -> Self {
        Self {
            repository,
            sessions,
            reading: Mutex::default(),
        }
    }

    /// For the last days, today included. The first time takes a few seconds,
    /// to read every conversation. `None` for all the agents.
    pub async fn report(
        &self,
        agent: Option<AgentKind>,
        days: u32,
    ) -> Result<TokenReport, AppError> {
        self.read_news(blocking(|| Ok(token_files::list())).await?)
            .await?;
        let today = Local::now().date_naive();
        let before = Days::new(days.saturating_sub(1).into());
        let first_day = today.checked_sub_days(before).unwrap_or(today);
        let groups = self.repository.groups(agent, first_day).await?;
        let worktrees: Vec<_> = self
            .sessions
            .with_worktree()
            .await?
            .into_iter()
            .filter_map(|session| Some((session.worktree?.path, session.repo_path)))
            .collect();
        Ok(TokenReport::new(&groups, &worktrees))
    }

    /// The ones that used any tokens, as of the last report.
    pub async fn agents(&self) -> Result<Vec<AgentKind>, AppError> {
        self.repository.agents().await
    }

    pub async fn session_totals(&self) -> Result<SessionTotals, AppError> {
        self.sessions.totals().await
    }

    async fn read_news(&self, files: Vec<TokenFile>) -> Result<(), AppError> {
        let _reading = self.reading.lock().await;
        let mut known = self.repository.progress().await?;
        for file in files {
            let key = (file.agent, file.name.clone());
            let mut progress = known.remove(&key).unwrap_or_default();
            if progress.position == file.size {
                continue;
            }
            let before = progress.position;
            // The agent may have just deleted it.
            let Ok((progress, responses)) = blocking(move || {
                let responses = token_files::read(&file, &mut progress)
                    .map_err(|error| AppError::Internal(error.to_string()))?;
                Ok((progress, responses))
            })
            .await
            else {
                continue;
            };
            if progress.position != before {
                let (agent, name) = key;
                self.repository
                    .save(agent, &name, &progress, &responses)
                    .await?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use chrono::Utc;

    use super::*;
    use crate::infra::database;

    fn answer(id: &str, output: u32) -> String {
        let now = Utc::now().to_rfc3339();
        format!(
            r#"{{"type":"assistant","timestamp":"{now}","cwd":"/code/app","message":{{"id":"{id}","model":"claude-opus-5-6","usage":{{"input_tokens":1,"output_tokens":{output}}}}}}}"#
        ) + "\n"
    }

    fn file(path: &Path) -> TokenFile {
        TokenFile {
            agent: AgentKind::Claude,
            name: path.file_name().unwrap().to_string_lossy().into_owned(),
            path: path.to_owned(),
            size: fs::metadata(path).unwrap().len(),
        }
    }

    #[tokio::test]
    async fn counts_each_response_once() {
        let data = tempfile::TempDir::new().unwrap();
        let pool = database::open(&data.path().join("boughs.db"))
            .await
            .unwrap();
        let tokens = TokenRepository::new(pool.clone());
        let service = TokenService::new(tokens, SessionRepository::new(pool));
        let used = async || {
            let today = Local::now().date_naive();
            // The test may run at midnight.
            let yesterday = today.pred_opt().unwrap();
            let groups = service.repository.groups(None, yesterday).await.unwrap();
            groups.iter().map(|group| group.tokens.output).sum::<i64>()
        };

        let first = data.path().join("a.jsonl");
        fs::write(&first, answer("m1", 10) + &answer("m1", 10)).unwrap();
        service.read_news(vec![file(&first)]).await.unwrap();
        service.read_news(vec![file(&first)]).await.unwrap();
        assert_eq!(used().await, 10);

        // One that goes on from the first, with a copy of it.
        let second = data.path().join("b.jsonl");
        fs::write(&second, answer("m1", 10) + &answer("m2", 5)).unwrap();
        fs::write(
            &first,
            answer("m1", 10) + &answer("m1", 10) + &answer("m3", 1),
        )
        .unwrap();
        let files = vec![file(&first), file(&second)];
        service.read_news(files).await.unwrap();
        assert_eq!(used().await, 16);

        // Claude Code deletes old conversations.
        fs::remove_file(&first).unwrap();
        service.read_news(Vec::new()).await.unwrap();
        assert_eq!(used().await, 16);
        assert_eq!(service.agents().await.unwrap(), [AgentKind::Claude]);
    }

    #[tokio::test]
    async fn adds_up_the_time_at_work() {
        let data = tempfile::TempDir::new().unwrap();
        let pool = database::open(&data.path().join("boughs.db"))
            .await
            .unwrap();
        let sessions = SessionRepository::new(pool.clone());
        assert_eq!(sessions.totals().await.unwrap().since, None);
        let now = Utc::now();
        let at = |minutes| now - chrono::TimeDelta::minutes(minutes);
        for (id, removed) in [("a", None), ("b", Some(now))] {
            sqlx::query(
                "INSERT INTO sessions (id, agent, claude_session_id, repo_path, status,
                                       created_at, updated_at, merged_at, removed_at)
                 VALUES (?1, 'claude', ?1, '/code/app', 'Done', ?2, ?2, ?3, ?3)",
            )
            .bind(id)
            .bind(at(60))
            .bind(removed)
            .execute(&pool)
            .await
            .unwrap();
        }
        // The second one is still at work.
        for (id, status, minutes) in [
            ("a", "Starting", 60),
            ("a", "Working", 50),
            ("b", "Working", 45),
            ("a", "Done", 30),
        ] {
            sqlx::query(
                "INSERT INTO status_changes (session_id, status, changed_at) VALUES (?1, ?2, ?3)",
            )
            .bind(id)
            .bind(status)
            .bind(at(minutes))
            .execute(&pool)
            .await
            .unwrap();
        }
        let totals = sessions.totals().await.unwrap();
        assert_eq!((totals.sessions, totals.merged), (2, 1));
        assert_eq!(totals.since, Some(at(60)));
        let worked = totals.worked_seconds - 65 * 60;
        assert!((-1..=5).contains(&worked), "{worked}");
    }
}
