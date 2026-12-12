use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::{Limits, Model};

/// The assistant's settings beyond the model: what a person may do with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssistantSettings {
    /// The model's name as the settings give it, for `GET /assistant`.
    pub model_name: String,
    pub limits: Limits,
    /// Offer the propose tools (`assistant.allow_proposals`).
    pub allow_proposals: bool,
    pub max_turns: u32,
    pub max_message_chars: usize,
    /// Turns one user may take in 24 hours.
    pub daily_turns: u32,
    /// Days a conversation is kept after its last turn.
    pub retention_days: u32,
    /// Turns in flight across the server.
    pub concurrency: usize,
}

/// Why a turn may not start now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Busy {
    #[error("a turn of this person's is still being answered")]
    Person,
    #[error("the assistant is answering as many turns as it may")]
    Server,
}

/// The model and the settings every turn shares, with the places turns take. Cheap to share.
pub struct Assistant {
    model: Arc<dyn Model>,
    settings: AssistantSettings,
    slots: Arc<Semaphore>,
    asking: Arc<Mutex<HashSet<String>>>,
}

/// A turn's place: one of `concurrency`, and the person's only one. Dropping it frees both.
pub struct Admitted {
    _slot: OwnedSemaphorePermit,
    user_id: String,
    asking: Arc<Mutex<HashSet<String>>>,
}

impl Drop for Admitted {
    fn drop(&mut self) {
        let mut asking = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        asking.remove(&self.user_id);
    }
}

impl Assistant {
    pub fn new(model: Arc<dyn Model>, settings: AssistantSettings) -> Self {
        let slots = Arc::new(Semaphore::new(settings.concurrency.max(1)));
        Self {
            model,
            settings,
            slots,
            asking: Arc::default(),
        }
    }

    pub fn settings(&self) -> &AssistantSettings {
        &self.settings
    }

    pub fn model(&self) -> &dyn Model {
        self.model.as_ref()
    }

    /// Takes a place for one turn of `user_id`, or says why there is none. Never waits.
    pub fn admit(&self, user_id: &str) -> Result<Admitted, Busy> {
        let mut asking = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        if asking.contains(user_id) {
            return Err(Busy::Person);
        }
        let slot = Arc::clone(&self.slots)
            .try_acquire_owned()
            .map_err(|_| Busy::Server)?;
        asking.insert(user_id.to_owned());
        Ok(Admitted {
            _slot: slot,
            user_id: user_id.to_owned(),
            asking: Arc::clone(&self.asking),
        })
    }
}
