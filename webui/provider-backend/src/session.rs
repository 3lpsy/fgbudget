use std::future::Future;

use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use fgbudget_webui_model::BackendError;

use crate::api::{Api, SessionState};
use crate::signed_out;

impl Api {
    /// A multi-request write captures this before it starts and checks it before each submission.
    pub fn session_generation(self) -> u64 {
        *self.session_request.peek()
    }

    pub(crate) fn for_session<F: Future>(self, work: F) -> impl Future<Output = Option<F::Output>> {
        let started = self.session_generation();
        crate::session_work::while_current(work, move || self.session_generation() == started)
    }

    fn advance_session_request(mut self) -> u64 {
        self.toasts.write().clear();
        let next = self.session_request.peek().wrapping_add(1);
        self.session_request.set(next);
        next
    }

    /// A session refresh gates every budget control, including when switching budgets fails.
    pub fn check_session(mut self) {
        let request = self.advance_session_request();
        self.session.set(SessionState::Checking);
        let backend = self.backend();
        spawn_forever(async move {
            let found = backend.session().await;
            if *self.session_request.peek() != request {
                return;
            }
            self.session.set(match found {
                Ok(found) => SessionState::SignedIn(found),
                Err(BackendError::Unauthenticated) => SessionState::SignedOut,
                Err(error) => SessionState::Unreachable(error.to_string()),
            });
        });
    }

    pub fn sign_out(self) {
        let backend = self.backend();
        spawn_forever(async move {
            // Signed out here either way: a failed call must not leave the budget on screen.
            let _ = backend.sign_out().await;
            // The session was this browser's, so its other tabs leave with this one.
            signed_out::announce();
            self.end_session();
        });
    }

    /// Shows the sign-in page: the session is over, here or in another tab.
    pub(crate) fn end_session(self) {
        self.advance_session_request();
        let (mut session, mut ended) = (self.session, self.ended);
        if matches!(*session.peek(), SessionState::SignedIn(_)) {
            ended.set(true);
        }
        session.set(SessionState::SignedOut);
    }

    /// Switches every page to another budget and remembers the choice.
    pub fn open_budget(self, id: &str) {
        self.backend().open_budget(id);
        self.check_session();
        self.changed();
    }
}
