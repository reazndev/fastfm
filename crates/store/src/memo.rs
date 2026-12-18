//! Cache user lookups for a second, invalidating changed users as soon as their write commits.
//! The time limit covers changes made by another process.

use std::collections::HashMap;
use std::sync::{PoisonError, RwLock};
use std::time::{Duration, Instant};

use crate::{MirroredUser, UserId};

/// How long an answer may be served without a write in this process.
const MAX_AGE: Duration = Duration::from_secs(1);

/// More names than this and the memo starts over, so odd names cannot grow it without bound.
const MAX_NAMES: usize = 4096;

/// A valid answer from the memo: the user, or `None` when no such user is mirrored.
#[derive(Debug)]
pub(crate) struct Remembered(pub(crate) Option<MirroredUser>);

/// One remembered answer: `None` when no such user is mirrored.
#[derive(Debug, Clone)]
struct Answer {
    generation: u64,
    read_at: Instant,
    user: Option<MirroredUser>,
}

#[derive(Clone, Copy)]
pub(crate) enum Invalidation {
    None,
    User(UserId),
    All,
}

#[derive(Debug, Default)]
struct State {
    generation: u64,
    answers: HashMap<String, Answer>,
    changed: HashMap<UserId, u64>,
}

#[derive(Debug, Default)]
pub(crate) struct UserMemo(RwLock<State>);

impl UserMemo {
    /// Before reading from SQLite, record which writes that read must see.
    pub(crate) fn generation(&self) -> u64 {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .generation
    }

    pub(crate) fn written(&self, invalidation: Invalidation) {
        if matches!(invalidation, Invalidation::None) {
            return;
        }
        let mut state = self.0.write().unwrap_or_else(PoisonError::into_inner);
        state.generation += 1;
        let generation = state.generation;
        if let Invalidation::User(id) = invalidation
            && state.changed.len() < MAX_NAMES
        {
            state.changed.insert(id, generation);
        } else {
            state.answers.clear();
            state.changed.clear();
        }
    }

    pub(crate) fn get(&self, name: &str) -> Option<Remembered> {
        let state = self.0.read().unwrap_or_else(PoisonError::into_inner);
        let answer = state.answers.get(name)?;
        let changed = answer.user.as_ref().and_then(|u| state.changed.get(&u.id));
        let valid =
            changed.is_none_or(|&g| g <= answer.generation) && answer.read_at.elapsed() < MAX_AGE;
        valid.then(|| Remembered(answer.user.clone()))
    }

    pub(crate) fn put(&self, name: &str, generation: u64, user: Option<MirroredUser>) {
        let mut state = self.0.write().unwrap_or_else(PoisonError::into_inner);
        // A concurrent commit may have invalidated the answer during the SQLite read.
        if generation != state.generation {
            return;
        }
        if state.answers.len() >= MAX_NAMES {
            state.answers.clear();
            state.changed.clear();
        }
        state.answers.insert(
            name.to_owned(),
            Answer {
                generation,
                read_at: Instant::now(),
                user,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_or_a_later_generation_hides_the_answer() {
        let memo = UserMemo::default();
        let read_at = memo.generation();
        memo.put("a", read_at, None);
        assert!(memo.get("a").is_some_and(|answer| answer.0.is_none()));
        assert!(memo.get("A").is_none(), "names are remembered as requested");
        memo.written(Invalidation::All);
        assert!(memo.get("a").is_none());
        // An answer read before a write that committed meanwhile is never served.
        memo.put("b", read_at, None);
        assert!(memo.get("b").is_none());
    }

    #[tokio::test]
    async fn user_writes_invalidate_all_spellings_but_leave_other_users_cached() {
        let store = crate::Store::open_in_memory().unwrap();
        let alice = store.ensure_user("Alice").await.unwrap();
        store.ensure_user("Bob").await.unwrap();
        for name in ["Alice", "alice", "Bob"] {
            store.user_by_name(name).await.unwrap();
        }
        let memo = store.user_memo();
        assert_eq!(store.ensure_user("ALICE").await.unwrap(), alice);
        store.set_reconciled_at(alice, 5).await.unwrap();
        assert!(memo.get("Alice").is_some());
        store.touch_user(alice).await.unwrap();
        assert!(memo.get("Alice").is_none());
        assert!(memo.get("alice").is_none());
        assert!(memo.get("Bob").is_some());
    }
}
