use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    ops::AddAssign,
    path::Path,
};

use chrono::{DateTime, NaiveDate, Utc};

use crate::domain::{agent::AgentKind, prices};

/// What a response used. Each token is in only one of the fields.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    /// Without what the cache has to do with.
    pub input: i64,
    /// Kept for the shortest time the API offers, which is the default.
    pub cache_write: i64,
    pub cache_write_long: i64,
    pub cache_read: i64,
    /// Includes the thinking.
    pub output: i64,
}

impl Tokens {
    pub fn prompt(&self) -> i64 {
        self.input + self.cache_write + self.cache_write_long + self.cache_read
    }
}

/// One answer of a model. A turn of an agent has many.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// Unique in the agent, so that no response counts twice.
    pub id: String,
    pub at: DateTime<Utc>,
    pub model: String,
    pub is_fast: bool,
    pub tokens: Tokens,
}

/// The responses of a conversation with the same day, model and price.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenGroup {
    pub agent: AgentKind,
    pub conversation: String,
    /// Where the agent was running.
    pub folder: String,
    /// In the time zone of the computer.
    pub day: NaiveDate,
    pub model: String,
    pub is_fast: bool,
    pub is_long: bool,
    pub tokens: Tokens,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Amount {
    pub tokens: i64,
    /// In dollars. Without the models that have no known price.
    pub cost: f64,
}

impl AddAssign for Amount {
    fn add_assign(&mut self, other: Self) {
        self.tokens += other.tokens;
        self.cost += other.cost;
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct TokenMix {
    pub input: Amount,
    pub cache_write: Amount,
    pub cache_read: Amount,
    pub output: Amount,
}

#[derive(Debug, PartialEq)]
pub struct ModelUse {
    pub agent: AgentKind,
    pub model: String,
    pub amount: Amount,
    pub has_price: bool,
}

#[derive(Debug, PartialEq)]
pub struct AgentUse {
    pub agent: AgentKind,
    pub amount: Amount,
    pub conversations: usize,
}

/// What the agents used in some days. The lists start with the largest cost.
#[derive(Debug, Default, PartialEq)]
pub struct TokenReport {
    pub total: Amount,
    pub mix: TokenMix,
    /// Without the days when nothing was used. Oldest first.
    pub days: Vec<(NaiveDate, Amount)>,
    pub agents: Vec<AgentUse>,
    pub models: Vec<ModelUse>,
    /// By the path of the folder.
    pub projects: Vec<(String, Amount)>,
}

impl TokenReport {
    /// What ran in a worktree, given with its project, counts for the project.
    pub fn new(groups: &[TokenGroup], worktrees: &[(String, String)]) -> Self {
        let mut report = Self::default();
        let mut days = BTreeMap::<_, Amount>::new();
        let mut agents = HashMap::<_, (Amount, BTreeSet<&str>)>::new();
        let mut models = HashMap::<_, (Amount, bool)>::new();
        let mut projects = HashMap::<_, Amount>::new();
        for group in groups {
            let tokens = &group.tokens;
            let cost = prices::cost(&group.model, group.is_fast, group.is_long, tokens);
            let has_price = cost.is_some();
            let cost = cost.unwrap_or_default();
            let mut amount = Amount::default();
            for (part, tokens, cost) in [
                (&mut report.mix.input, tokens.input, cost.input),
                (
                    &mut report.mix.cache_write,
                    tokens.cache_write + tokens.cache_write_long,
                    cost.cache_write,
                ),
                (
                    &mut report.mix.cache_read,
                    tokens.cache_read,
                    cost.cache_read,
                ),
                (&mut report.mix.output, tokens.output, cost.output),
            ] {
                let used = Amount { tokens, cost };
                *part += used;
                amount += used;
            }
            report.total += amount;
            *days.entry(group.day).or_default() += amount;
            let (of_agent, conversations) = agents.entry(group.agent).or_default();
            *of_agent += amount;
            conversations.insert(&group.conversation);
            let (of_model, is_known) = models.entry((group.agent, &group.model)).or_default();
            *of_model += amount;
            *is_known = has_price;
            let project = project_of(&group.folder, worktrees);
            *projects.entry(project).or_default() += amount;
        }
        report.days = days.into_iter().collect();
        report.agents = agents
            .into_iter()
            .map(|(agent, (amount, conversations))| AgentUse {
                agent,
                amount,
                conversations: conversations.len(),
            })
            .collect();
        report.models = models
            .into_iter()
            .map(|((agent, model), (amount, has_price))| ModelUse {
                agent,
                model: model.clone(),
                amount,
                has_price,
            })
            .collect();
        report.projects = projects
            .into_iter()
            .map(|(path, amount)| (path.to_owned(), amount))
            .collect();
        report.agents.sort_by(|a, b| largest(&a.amount, &b.amount));
        report
            .models
            .sort_by(|a, b| largest(&a.amount, &b.amount).then_with(|| a.model.cmp(&b.model)));
        report
            .projects
            .sort_by(|a, b| largest(&a.1, &b.1).then_with(|| a.0.cmp(&b.0)));
        report
    }
}

fn largest(a: &Amount, b: &Amount) -> std::cmp::Ordering {
    b.cost
        .total_cmp(&a.cost)
        .then_with(|| b.tokens.cmp(&a.tokens))
}

fn project_of<'a>(folder: &'a str, worktrees: &'a [(String, String)]) -> &'a str {
    worktrees
        .iter()
        .find(|(worktree, _)| Path::new(folder).starts_with(worktree))
        .map_or(folder, |(_, project)| project)
}

/// What the sessions of Boughs did since the first one. Removed ones count too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionTotals {
    pub sessions: u32,
    /// Two sessions that work at the same time count twice.
    pub worked_seconds: i64,
    pub merged: u32,
    /// `None` if there were no sessions.
    pub since: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(agent: AgentKind, conversation: &str, folder: &str, day: u32) -> TokenGroup {
        TokenGroup {
            agent,
            conversation: conversation.into(),
            folder: folder.into(),
            day: NaiveDate::from_ymd_opt(2027, 1, day).unwrap(),
            model: "claude-opus-5-6".into(),
            is_fast: false,
            is_long: false,
            tokens: Tokens {
                input: 1_000_000,
                output: 100_000,
                ..Tokens::default()
            },
        }
    }

    #[test]
    fn adds_up_by_day_agent_model_and_project() {
        let unknown = TokenGroup {
            model: "gpt-99".into(),
            ..group(AgentKind::Codex, "c", "/code/site", 3)
        };
        let groups = [
            group(AgentKind::Claude, "a", "/code/app", 1),
            group(AgentKind::Claude, "a", "/code/app", 3),
            group(AgentKind::Claude, "b", "/trees/app-1/src", 3),
            unknown,
        ];
        let worktrees = [("/trees/app-1".to_owned(), "/code/app".to_owned())];
        let report = TokenReport::new(&groups, &worktrees);

        let amount = |tokens, cost| Amount { tokens, cost };
        assert_eq!(report.total, amount(4_400_000, 18.0));
        assert_eq!(report.mix.input, amount(4_000_000, 12.0));
        assert_eq!(report.mix.output, amount(400_000, 6.0));
        let days: Vec<_> = report.days.iter().map(|(_, amount)| *amount).collect();
        assert_eq!(days, [amount(1_100_000, 6.0), amount(3_300_000, 12.0)]);
        let agents: Vec<_> = report
            .agents
            .iter()
            .map(|used| (used.agent, used.conversations))
            .collect();
        assert_eq!(agents, [(AgentKind::Claude, 2), (AgentKind::Codex, 1)]);
        let models: Vec<_> = report
            .models
            .iter()
            .map(|used| (used.model.as_str(), used.has_price))
            .collect();
        assert_eq!(models, [("claude-opus-5-6", true), ("gpt-99", false)]);
        assert_eq!(
            report.projects,
            [
                ("/code/app".into(), amount(3_300_000, 18.0)),
                ("/code/site".into(), amount(1_100_000, 0.0)),
            ]
        );
    }
}
