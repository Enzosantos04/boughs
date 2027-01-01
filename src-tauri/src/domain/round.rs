//! Tells when work is over, once per round. A round starts when a session works
//! and ends when the user can be told that it is over.

use std::collections::{HashMap, HashSet};

use crate::domain::session::SessionId;

/// What matters about an open session to know whether its work is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    pub parent_id: Option<SessionId>,
    /// Its turn ended, and not with an error.
    pub is_done: bool,
    /// It works, something will wake it or the ones it started are not over.
    pub goes_on: bool,
    /// It waits for an answer from the session that started it.
    pub is_asking: bool,
}

/// What the user can be told about a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finished {
    /// One that the user started, along with the ones that worked for it.
    /// `subagents` is 0 if there were none, or if one still waits for an answer.
    Main { subagents: usize },
    /// One that another session started. `remaining` are the others that work
    /// for the same main session.
    Subagent { remaining: usize },
}

/// The open rounds, with the sessions that worked for the owner of each one.
#[derive(Debug, Default)]
pub struct Rounds(HashMap<SessionId, HashSet<SessionId>>);

impl Rounds {
    /// A session is at work, and so are the ones above it.
    pub fn work(&mut self, id: SessionId, parent: impl Fn(SessionId) -> Option<SessionId>) {
        self.0.entry(id).or_default();
        let mut above = parent(id);
        while let Some(owner) = above {
            self.0.entry(owner).or_default().insert(id);
            above = parent(owner);
        }
    }

    /// Ends the rounds that are over, given all the open sessions. Each one is
    /// returned only once.
    pub fn settle(&mut self, open: &HashMap<SessionId, Standing>) -> Vec<(SessionId, Finished)> {
        self.0.retain(|id, _| open.contains_key(id));
        let over = |id: &SessionId| {
            let session = open[id];
            session.is_done && !session.goes_on && !session.is_asking
        };
        let ids: Vec<_> = self.0.keys().copied().filter(over).collect();
        ids.into_iter()
            .filter_map(|id| {
                let helpers = self.0.remove(&id)?;
                let finished = if open[&id].parent_id.is_some() {
                    Finished::Subagent {
                        remaining: remaining(open, id),
                    }
                } else {
                    let is_asked = helpers
                        .iter()
                        .any(|id| open.get(id).is_some_and(|session| session.is_asking));
                    Finished::Main {
                        subagents: if is_asked { 0 } else { helpers.len() },
                    }
                };
                Some((id, finished))
            })
            .collect()
    }
}

/// The other subagents of the same main session whose work is not over.
fn remaining(open: &HashMap<SessionId, Standing>, id: SessionId) -> usize {
    let main = main_of(open, id);
    open.iter()
        .filter(|(other, session)| {
            **other != id
                && **other != main
                && (session.goes_on || session.is_asking)
                && main_of(open, **other) == main
        })
        .count()
}

fn main_of(open: &HashMap<SessionId, Standing>, mut id: SessionId) -> SessionId {
    while let Some(parent) = open.get(&id).and_then(|session| session.parent_id) {
        id = parent;
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORKING: Standing = Standing {
        parent_id: None,
        is_done: false,
        goes_on: true,
        is_asking: false,
    };
    const DONE: Standing = Standing {
        is_done: true,
        goes_on: false,
        ..WORKING
    };

    #[test]
    fn ends_a_round_once() {
        let id = SessionId::generate();
        let mut rounds = Rounds::default();
        assert_eq!(rounds.settle(&[(id, DONE)].into()), []);
        rounds.work(id, |_| None);
        assert_eq!(rounds.settle(&[(id, WORKING)].into()), []);
        let finished = (id, Finished::Main { subagents: 0 });
        assert_eq!(rounds.settle(&[(id, DONE)].into()), [finished]);
        assert_eq!(rounds.settle(&[(id, DONE)].into()), []);

        // It ended before its work did.
        rounds.work(id, |_| None);
        assert_eq!(rounds.settle(&HashMap::new()), []);
        assert_eq!(rounds.settle(&[(id, DONE)].into()), []);
    }

    #[test]
    fn counts_the_others_of_the_same_main_session() {
        let ids: [SessionId; 6] = std::array::from_fn(|_| SessionId::generate());
        let [main, a, b, below_b, other_main, other] = ids;
        let of = |parent, standing| Standing {
            parent_id: Some(parent),
            ..standing
        };
        let asking = Standing {
            is_asking: true,
            ..DONE
        };
        let mut open = HashMap::from([
            (main, WORKING),
            (a, of(main, DONE)),
            (b, of(main, WORKING)),
            (below_b, of(b, asking)),
            (other_main, WORKING),
            (other, of(other_main, WORKING)),
        ]);
        let mut rounds = Rounds::default();
        for id in ids {
            rounds.work(id, |id| open[&id].parent_id);
        }
        assert_eq!(
            rounds.settle(&open),
            [(a, Finished::Subagent { remaining: 2 })]
        );

        open.insert(main, DONE);
        open.insert(b, of(main, DONE));
        let finished = rounds.settle(&open);
        assert!(finished.contains(&(b, Finished::Subagent { remaining: 1 })));
        // One of them waits for an answer, so they did not all finish.
        assert!(finished.contains(&(main, Finished::Main { subagents: 0 })));
    }
}
