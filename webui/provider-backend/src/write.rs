use std::future::Future;

use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use fgbudget_webui_model::BackendError;

use crate::api::{Api, use_api};

/// One form's write. The form stays open and busy until the server answers: a refusal is said
/// beside what was typed, so nothing has to be entered twice.
#[derive(Clone, Copy, PartialEq)]
pub struct Write {
    api: Api,
    busy: Signal<bool>,
    problem: Signal<String>,
    conflict: &'static str,
}

pub fn use_write() -> Write {
    let api = use_api();
    let busy = use_signal(|| false);
    let problem = use_signal(String::new);
    let conflict = "";
    Write {
        api,
        busy,
        problem,
        conflict,
    }
}

/// How a refusal reads beside the form: a 409 in the form's own words when it has them.
pub(crate) fn refusal(error: &BackendError, conflict: &str) -> String {
    match error {
        BackendError::Conflict(_) if !conflict.is_empty() => conflict.to_owned(),
        other => other.to_string(),
    }
}

impl Write {
    /// The same write, saying `conflict` beside the form when the server answers 409, for a
    /// clash the form can say how to mend. Without it the server's words are shown.
    pub fn on_conflict(self, conflict: &'static str) -> Self {
        Self { conflict, ..self }
    }

    pub fn is_busy(self) -> bool {
        *self.busy.read()
    }

    /// Why the last attempt did not go through, empty when nothing is wrong.
    pub fn problem(self) -> String {
        self.problem.read().clone()
    }

    /// Says what is wrong with the form before anything is sent.
    pub fn refuse(self, why: impl Into<String>) {
        let mut problem = self.problem;
        problem.set(why.into());
    }

    /// Call when the form is edited: the old refusal no longer describes it.
    pub fn clear(self) {
        let mut problem = self.problem;
        if !problem.peek().is_empty() {
            problem.set(String::new());
        }
    }

    /// Sends the write. On success everything loaded goes stale, `said` is the toast (empty
    /// for none) and `ondone` closes the form. On a refusal the form stays as it is.
    pub fn submit<T: 'static>(
        self,
        work: impl Future<Output = Result<T, BackendError>> + 'static,
        said: impl FnOnce(&T) -> String + 'static,
        ondone: EventHandler<()>,
    ) {
        let (api, mut busy, mut problem, conflict) =
            (self.api, self.busy, self.problem, self.conflict);
        if *busy.peek() {
            return;
        }
        busy.set(true);
        problem.set(String::new());
        // Runs to its end even if the form is closed meanwhile: the request is already sent.
        let work = api.for_session(work);
        spawn_forever(async move {
            let Some(answer) = work.await else { return };
            // The form's signals are gone once it has closed; then only the toast is left.
            let is_open = busy.try_write().map(|mut busy| *busy = false).is_ok();
            match answer {
                Ok(value) => {
                    api.changed();
                    let said = said(&value);
                    if !said.is_empty() {
                        api.toast(said);
                    }
                    if is_open {
                        ondone.call(());
                    }
                }
                Err(BackendError::Unauthenticated) => {
                    api.handle_error(&BackendError::Unauthenticated);
                }
                Err(error) if is_open => problem.set(refusal(&error, conflict)),
                Err(error) => api.handle_error(&error),
            }
        });
    }
}
