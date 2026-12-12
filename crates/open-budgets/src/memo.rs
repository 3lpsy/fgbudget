use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How many answers one budget remembers before it starts over.
const CAPACITY: usize = 64;

type Answers = HashMap<String, Arc<dyn Any + Send + Sync>>;

/// What was worked out from a live copy since it last changed. Every write to the copy empties
/// it, so an answer found here is the one a fresh read would give. Read and fill it only while
/// holding a lease of the budget, read or write, and put into the key everything else the
/// answer depends on.
#[derive(Default)]
pub struct Memo {
    answers: Mutex<Answers>,
}

impl Memo {
    // An answer is put whole or not at all, so a panic elsewhere cannot leave the map torn.
    fn answers(&self) -> MutexGuard<'_, Answers> {
        self.answers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The answer remembered under `key`, when there is one of this type.
    pub fn get<T: Any + Send + Sync>(&self, key: &str) -> Option<Arc<T>> {
        let found = self.answers().get(key).cloned()?;
        found.downcast::<T>().ok()
    }

    /// Remembers `answer` under `key` until the copy next changes.
    pub fn put<T: Any + Send + Sync>(&self, key: String, answer: T) -> Arc<T> {
        let answer = Arc::new(answer);
        let mut answers = self.answers();
        if answers.len() >= CAPACITY {
            answers.clear();
        }
        answers.insert(key, answer.clone());
        answer
    }

    pub(crate) fn clear(&self) {
        self.answers().clear();
    }
}
