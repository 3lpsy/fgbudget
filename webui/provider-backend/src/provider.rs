use std::rc::Rc;

use dioxus::prelude::*;
use fgbudget_webui_model::Backend;

use crate::api::{Api, SessionState};
use crate::returned::{is_hidden, returned};
use crate::signed_out;

/// The backend the app runs on, in a form a component can take as a prop.
#[derive(Clone)]
pub struct BackendSource(Rc<dyn Backend>);

impl BackendSource {
    pub fn new(backend: impl Backend + 'static) -> Self {
        Self(Rc::new(backend))
    }
}

impl PartialEq for BackendSource {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Puts the backend above everything, so the session and the shown month outlive any page.
#[component]
pub fn BackendProvider(source: BackendSource, children: Element) -> Element {
    let backend = use_signal(move || source.0);
    let session = use_signal(|| SessionState::Checking);
    let session_request = use_signal(|| 0_u64);
    let revision = use_signal(|| 0_u64);
    let month = use_signal(move || backend.peek().clock().today.month());
    let toasts = use_signal(Vec::new);
    let next_toast = use_signal(|| 0_u64);
    let ended = use_signal(|| false);
    let inbox_counts = use_signal(|| None);
    let proposals = use_signal(Default::default);
    let sync_looks = use_signal(|| 0_u8);
    let api = use_context_provider(|| Api {
        backend,
        session,
        session_request,
        revision,
        month,
        toasts,
        next_toast,
        ended,
        inbox_counts,
        proposals,
        sync_looks,
    });
    use_hook(move || api.check_session());
    // A change made elsewhere shows when the page is looked at again, without a reload.
    use_hook(move || {
        spawn(async move {
            loop {
                returned().await;
                if !is_hidden() {
                    api.changed();
                }
            }
        })
    });
    // A sign-out in another tab ended the session this one shares with it.
    use_hook(move || {
        spawn(async move {
            loop {
                signed_out::elsewhere().await;
                api.end_session();
            }
        })
    });
    rsx! {
        {children}
    }
}
