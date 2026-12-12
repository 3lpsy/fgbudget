use dioxus::prelude::*;
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{BackendError, Transaction};
use fgbudget_webui_provider_backend::Api;

use super::words::{Asked, Request, fill_for, request_for};
use crate::draft::Draft;

/// Whether the server has the model that suggests categories switched on, by its `about`.
pub fn use_can_suggest() -> bool {
    let about = use_backend_resource(|backend| async move { backend.about().await });
    matches!(about.state(), ResourceState::Ready(about) if about.features.categorizer)
}

/// What the sparkle button goes by, as the form stood when it was last drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ground {
    pub default_account: String,
    /// The categories the field offers.
    pub known: Vec<String>,
}

/// The one question a transaction sheet asks the model, shared by its button, its line and
/// its shortcut.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Suggesting {
    saved: Signal<Option<Transaction>>,
    asked: Signal<Asked>,
    is_busy: Signal<bool>,
    /// The server answered that it has no model: the button goes.
    is_off: Signal<bool>,
    /// None while the form shows no button: a transfer, a split, or no model.
    ground: Signal<Option<Ground>>,
}

pub(crate) fn use_suggesting() -> Suggesting {
    use_context::<Suggesting>()
}

/// Provides the sheet's question at the caller's scope. `saved` is the transaction as the
/// server holds it, none for one being added.
pub(crate) fn use_suggesting_provider(saved: Option<Transaction>) -> Suggesting {
    let saved = use_signal(move || saved);
    let asked = use_signal(|| Asked::Idle);
    let is_busy = use_signal(|| false);
    let is_off = use_signal(|| false);
    let ground = use_signal(|| None);
    use_context_provider(|| Suggesting {
        saved,
        asked,
        is_busy,
        is_off,
        ground,
    })
}

impl Suggesting {
    pub fn asked(self) -> Asked {
        self.asked.read().clone()
    }

    pub fn is_busy(self) -> bool {
        *self.is_busy.read()
    }

    pub fn is_off(self) -> bool {
        *self.is_off.read()
    }

    /// Whether the field holds the category the last answer suggested.
    pub fn is_filled(self, chosen: &str) -> bool {
        match &*self.asked.read() {
            Asked::Answered(suggested) => {
                !chosen.is_empty() && suggested.category_id.as_deref() == Some(chosen)
            }
            _ => false,
        }
    }

    /// Tells the question what the button on screen goes by, as it is drawn.
    pub fn stand_on(self, next: Ground) {
        let mut ground = self.ground;
        let next = Some(next);
        if *ground.peek() != next {
            ground.set(next);
        }
    }

    /// The button left the form. A request that ended with it must not keep the next one
    /// waiting; at a close the signals may be gone before the button that says so.
    pub fn leave(self) {
        let (mut ground, mut is_busy) = (self.ground, self.is_busy);
        if let Ok(mut held) = ground.try_write() {
            *held = None;
        }
        if let Ok(mut busy) = is_busy.try_write() {
            *busy = false;
        }
    }

    /// Alt+S asks, as the button does. The key's place counts, not the letter it types.
    pub fn on_key(self, event: &KeyboardEvent, api: Api, draft: Signal<Draft>) {
        if event.modifiers().alt() && event.code().to_string() == "KeyS" {
            event.prevent_default();
            self.ask(api, draft);
        }
    }

    /// Asks the model about the form as it stands. Nothing is written to the server: an
    /// answer fills an empty category field and is otherwise only shown.
    pub fn ask(self, api: Api, draft: Signal<Draft>) {
        let (mut asked, mut is_busy, mut is_off) = (self.asked, self.is_busy, self.is_off);
        let mut draft = draft;
        let Some(ground) = self.ground.peek().clone() else {
            return;
        };
        if *is_busy.peek() || *is_off.peek() {
            return;
        }
        let form = draft.peek().clone();
        let saved = self.saved.peek().clone();
        let request = match request_for(&form, saved.as_ref(), &ground.default_account) {
            Ok(request) => request,
            Err(why) => {
                asked.set(Asked::Failed(why.to_owned()));
                return;
            }
        };
        is_busy.set(true);
        if *asked.peek() == Asked::Idle {
            asked.set(Asked::Waiting);
        }
        let (backend, now) = (api.backend(), self.ground);
        spawn(async move {
            let answer = match &request {
                Request::Saved(id) => backend.suggest_for(id).await,
                Request::Draft(draft) => backend.suggest_draft(draft.clone()).await,
            };
            is_busy.set(false);
            match answer {
                Ok(suggested) => {
                    // The form may have changed kind, payee or amount while the model thought:
                    // an answer to the old question is dropped, never filled.
                    let (form, ground) = (draft.peek().clone(), now.peek().clone());
                    let Some(ground) = ground.filter(|ground| {
                        request_for(&form, saved.as_ref(), &ground.default_account).as_ref()
                            == Ok(&request)
                    }) else {
                        return asked.set(Asked::Idle);
                    };
                    if let Some(id) = fill_for(&suggested, &form.category_id, &ground.known) {
                        draft.write().category_id = id;
                    }
                    asked.set(Asked::Answered(suggested));
                }
                Err(BackendError::Unauthenticated) => {
                    api.handle_error(&BackendError::Unauthenticated);
                }
                Err(error) => {
                    if error.is_feature_disabled() {
                        is_off.set(true);
                    }
                    asked.set(Asked::Failed(error.to_string()));
                }
            }
        });
    }
}
