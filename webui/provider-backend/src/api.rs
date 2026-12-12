use std::future::Future;
use std::rc::Rc;

use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use fgbudget_webui_model::{Backend, BackendError, Clock, InboxCounts, Month, Session};

use crate::proposals::Proposals;
use crate::toast::{Toast, ToastAction, lifetime};

/// What a switched-off control says about why.
const READ_ONLY: &str = "This sign-in can only read";

/// The looks the shell owes a bank sync that was asked for: its first answer may come before
/// the server marks a bank as syncing.
const LOOKS_AFTER_SYNC_ASKED: u8 = 3;

/// Where the session stands. Nothing of the app shows until it is `SignedIn`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionState {
    Checking,
    SignedOut,
    SignedIn(Session),
    Unreachable(String),
}

/// The handle every component gets: the backend, the session, the month being looked at and
/// the revision that tells loaded data it is stale. Copy, like the signals it holds.
#[derive(Clone, Copy, PartialEq)]
pub struct Api {
    pub(crate) backend: Signal<Rc<dyn Backend>>,
    pub(crate) session: Signal<SessionState>,
    pub(crate) session_request: Signal<u64>,
    pub(crate) revision: Signal<u64>,
    pub(crate) month: Signal<Month>,
    pub(crate) toasts: Signal<Vec<Toast>>,
    pub(crate) next_toast: Signal<u64>,
    /// Whether a session ended while this page was open: by the button, or by the server.
    pub(crate) ended: Signal<bool>,
    /// The inbox counts an answer carried, and the revision they are true for.
    pub(crate) inbox_counts: Signal<Option<(u64, InboxCounts)>>,
    /// Whether proposals are on, how many wait, and the revision that is true for.
    pub(crate) proposals: Signal<Proposals>,
    /// The looks still owed to a bank sync someone asked for.
    pub(crate) sync_looks: Signal<u8>,
}

pub fn use_api() -> Api {
    use_context::<Api>()
}

impl Api {
    pub fn backend(self) -> Rc<dyn Backend> {
        self.backend.peek().clone()
    }

    pub fn clock(self) -> Clock {
        self.backend.peek().clock()
    }

    pub fn session(self) -> SessionState {
        self.session.read().clone()
    }

    /// False while signed out and for a credential that may only read.
    pub fn is_writer(self) -> bool {
        matches!(&*self.session.read(), SessionState::SignedIn(session) if session.can_write)
    }

    /// Whether the open budget's banks are this person's to manage: its owner or an admin.
    pub fn is_manager(self) -> bool {
        matches!(&*self.session.read(), SessionState::SignedIn(session) if session.is_manager())
    }

    /// Whether the server offers this person what only its admins get, such as its log.
    pub fn is_admin(self) -> bool {
        matches!(&*self.session.read(), SessionState::SignedIn(session) if session.is_admin())
    }

    /// Why a control that changes something is switched off, for its tooltip.
    pub fn read_only_reason(self) -> Option<&'static str> {
        (!self.is_writer()).then_some(READ_ONLY)
    }

    /// True once a session of this page has ended, so the gate can say so.
    pub fn is_ended(self) -> bool {
        *self.ended.read()
    }

    /// Counts the writes made here. A component that reads it loads again after each one.
    pub fn revision(self) -> u64 {
        *self.revision.read()
    }

    /// Says that something changed, so everything loaded is fetched again.
    pub fn changed(self) {
        let mut revision = self.revision;
        let next = *revision.peek() + 1;
        revision.set(next);
    }

    /// Keeps the counts an inbox answer carried, so the navigation asks for none. Call it from
    /// `run`'s `then`: they hold until the next write.
    pub fn know_inbox_counts(self, counts: InboxCounts) {
        let mut known = self.inbox_counts;
        known.set(Some((*self.revision.peek(), counts)));
    }

    /// The counts the last write answered, unless something was written since.
    pub fn known_inbox_counts(self) -> Option<InboxCounts> {
        let known = *self.inbox_counts.peek();
        known
            .filter(|(revision, _)| *revision == *self.revision.peek())
            .map(|(_, counts)| counts)
    }

    /// Says a bank sync was asked for, so the shell looks for what it brings on any page.
    pub fn sync_asked(self) {
        let mut looks = self.sync_looks;
        looks.set(LOOKS_AFTER_SYNC_ASKED);
    }

    /// The looks still owed to a sync that was asked for. A component that reads it draws
    /// again as they are spent.
    pub fn sync_looks(self) -> u8 {
        *self.sync_looks.read()
    }

    /// Spends one of those looks. False when none was left.
    pub fn take_sync_look(self) -> bool {
        let mut looks = self.sync_looks;
        let left = *looks.peek();
        if left > 0 {
            looks.set(left - 1);
        }
        left > 0
    }

    /// The month the budget shows. Shared, so it survives a visit to another page.
    pub fn month(self) -> Month {
        *self.month.read()
    }

    pub fn set_month(self, month: Month) {
        let mut shown = self.month;
        shown.set(month);
    }

    pub fn toasts(self) -> Vec<Toast> {
        self.toasts.read().clone()
    }

    pub fn dismiss(self, id: u64) {
        let mut toasts = self.toasts;
        toasts.write().retain(|toast| toast.id != id);
    }

    fn push(self, text: String, is_error: bool, action: Option<ToastAction>) {
        let (mut toasts, mut next) = (self.toasts, self.next_toast);
        let id = *next.peek() + 1;
        next.set(id);
        // One at a time is enough to read; the newest replaces the rest.
        let wait = lifetime(is_error, action.is_some());
        toasts.set(vec![Toast {
            id,
            text,
            is_error,
            action,
        }]);
        spawn_forever(async move {
            sleep(wait).await;
            self.dismiss(id);
        });
    }

    /// Confirms something that was done.
    pub fn toast(self, text: impl Into<String>) {
        self.push(text.into(), false, None);
    }

    /// Confirms something that was done and offers one action on it, such as its undo.
    pub fn offer(self, text: impl Into<String>, action: ToastAction) {
        let generation = self.session_generation();
        let action = ToastAction::new(action.label, move || {
            if self.session_generation() == generation {
                action.call();
            }
        });
        self.push(text.into(), false, Some(action));
    }

    /// A failure from the backend: signed out shows the sign-in page, a feature the server has
    /// switched off is said calmly, anything else says why.
    pub fn handle_error(self, error: &BackendError) {
        match error {
            BackendError::Unauthenticated => self.end_session(),
            BackendError::FeatureDisabled => self.push(error.to_string(), false, None),
            _ => self.push(error.to_string(), true, None),
        }
    }

    /// Runs a write to its end even if the component that asked has gone, then hands its
    /// answer to `then` and marks everything loaded as stale.
    pub fn run<T: 'static>(
        self,
        work: impl Future<Output = Result<T, BackendError>> + 'static,
        then: impl FnOnce(T) + 'static,
    ) {
        let work = self.for_session(work);
        spawn_forever(async move {
            let Some(answer) = work.await else { return };
            match answer {
                Ok(value) => {
                    self.changed();
                    then(value);
                }
                Err(error) => self.handle_error(&error),
            }
        });
    }

    /// A write whose only answer is that it worked: `done` is what the toast says.
    pub fn act(
        self,
        done: impl Into<String>,
        work: impl Future<Output = Result<(), BackendError>> + 'static,
    ) {
        let done = done.into();
        self.run(work, move |()| {
            if !done.is_empty() {
                self.toast(done);
            }
        });
    }
}

/// Waits in the browser. A poll loops on it; nothing else should.
#[cfg(target_arch = "wasm32")]
pub async fn sleep(milliseconds: u32) {
    gloo_timers::future::TimeoutFuture::new(milliseconds).await;
}

/// The host build has no timer; its toasts stay until dismissed.
#[cfg(not(target_arch = "wasm32"))]
pub async fn sleep(_milliseconds: u32) {
    std::future::pending::<()>().await;
}
