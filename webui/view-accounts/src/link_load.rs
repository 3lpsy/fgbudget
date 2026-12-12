//! Waiting on the bank's list of accounts: the sheet says it still asks, then stops waiting
//! on its own, long before the server would.
use dioxus::prelude::*;
use fgbudget_webui_provider_backend::sleep;

use crate::wait::{GIVE_UP_SECS, Patience, STILL_ASKING_SECS, patience};
use crate::write::put;

/// Where the sheet stands with the bank's list of accounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    Loading,
    /// The connection used its day of requests; the bank can be asked again after this long.
    Waiting(Option<u32>),
    Ready,
    Failed,
    /// The bank kept silent too long: the sheet stopped waiting and offers to ask again.
    Silent,
}

/// One sheet's asking of the bank. `turn` tells the answer to an asking the sheet gave up on
/// from the one it waits for; `waited` is how long the wait has lasted, in seconds.
#[derive(Clone, Copy)]
pub(crate) struct Ask {
    pub turn: Signal<u32>,
    pub waited: Signal<u32>,
    pub stage: Signal<Stage>,
}

pub(crate) fn use_ask(stage: Signal<Stage>) -> Ask {
    Ask {
        turn: use_signal(|| 0),
        waited: use_signal(|| 0),
        stage,
    }
}

impl Ask {
    pub(crate) fn turn(self) -> u32 {
        *self.turn.peek()
    }

    pub(crate) fn waited_secs(self) -> u32 {
        (self.waited)()
    }

    /// Whether the sheet still waits for the answer of this turn.
    pub(crate) fn is_waiting_for(self, turn: u32) -> bool {
        self.turn() == turn && *self.stage.peek() == Stage::Loading
    }

    /// A new turn, for "Try again": the sheet waits from the start.
    pub(crate) fn again(self) {
        let next = self.turn().wrapping_add(1);
        put(self.turn, next);
        put(self.waited, 0);
        put(self.stage, Stage::Loading);
    }

    /// Counts this turn's wait: it marks when the sheet says it still asks, then gives up.
    pub(crate) fn watch(self, turn: u32) {
        spawn(async move {
            let mut waited = 0;
            for mark in [STILL_ASKING_SECS, GIVE_UP_SECS] {
                sleep(mark.saturating_sub(waited).saturating_mul(1_000)).await;
                waited = mark;
                if !self.is_waiting_for(turn) {
                    return;
                }
                if patience(waited) == Patience::GaveUp {
                    put(self.stage, Stage::Silent);
                } else {
                    put(self.waited, waited);
                }
            }
        });
    }
}
