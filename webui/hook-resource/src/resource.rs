use std::rc::Rc;

use dioxus::prelude::*;
use fgbudget_webui_model::{Backend, BackendError};
use fgbudget_webui_provider_backend::use_api;

use crate::flight::Flight;
use crate::state::{ResourceState, reload_error, resource_state};

/// A handle over one fetch. Copy, like the signals it holds.
pub struct BackendResource<T: 'static> {
    inner: Resource<Result<T, Rc<BackendError>>>,
    last_good: Signal<Option<T>>,
}

impl<T> Clone for BackendResource<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for BackendResource<T> {}

impl<T> PartialEq for BackendResource<T> {
    fn eq(&self, other: &Self) -> bool {
        self.inner == other.inner && self.last_good == other.last_good
    }
}

impl<T: Clone> BackendResource<T> {
    pub fn state(&self) -> ResourceState<T> {
        resource_state(self.inner.read().as_ref(), self.last_good.read().as_ref())
    }

    /// Why the newest reload failed while an older value is still shown.
    pub fn reload_error(&self) -> Option<Rc<BackendError>> {
        reload_error(self.inner.read().as_ref(), self.last_good.read().as_ref())
    }

    /// Fetches again, keeping the current value until the answer lands.
    pub fn restart(&mut self) {
        self.inner.restart();
    }
}

/// Fetches through the shared backend. It runs again after every write made through `Api`,
/// and when a signal read in `fetch`, before its first await, changes.
pub fn use_backend_resource<T, F, Fut>(mut fetch: F) -> BackendResource<T>
where
    T: Clone + 'static,
    F: FnMut(Rc<dyn Backend>) -> Fut + 'static,
    Fut: Future<Output = Result<T, BackendError>> + 'static,
{
    let api = use_api();
    let mut last_good = use_signal(|| None::<T>);
    let inner = use_resource(move || {
        // Read so a write anywhere makes this stale.
        let _ = api.revision();
        let request = fetch(api.backend());
        async move {
            let _flight = Flight::start();
            request
                .await
                .inspect(|value| last_good.set(Some(value.clone())))
                .map_err(|error| {
                    // A signed-out answer belongs to the session; a toast for every list would be noise.
                    if error == BackendError::Unauthenticated {
                        api.handle_error(&error);
                    }
                    Rc::new(error)
                })
        }
    });
    BackendResource { inner, last_good }
}
