use std::rc::Rc;

use fgbudget_webui_model::BackendError;

/// What a view renders from.
#[derive(Debug, Clone)]
pub enum ResourceState<T> {
    Loading,
    Ready(T),
    Failed(Rc<BackendError>),
}

/// The state for the latest answer and the last value that loaded. A failed reload keeps
/// showing that value, but "not found" does not: the thing is gone, not merely unreachable.
pub(crate) fn resource_state<T: Clone>(
    landed: Option<&Result<T, Rc<BackendError>>>,
    last_good: Option<&T>,
) -> ResourceState<T> {
    match (landed, last_good) {
        (Some(Ok(value)), _) => ResourceState::Ready(value.clone()),
        (Some(Err(error)), Some(kept)) if !error.is_not_found() => {
            ResourceState::Ready(kept.clone())
        }
        (Some(Err(error)), _) => ResourceState::Failed(error.clone()),
        (None, Some(kept)) => ResourceState::Ready(kept.clone()),
        (None, None) => ResourceState::Loading,
    }
}

/// The failure hidden behind a kept value.
pub(crate) fn reload_error<T>(
    landed: Option<&Result<T, Rc<BackendError>>>,
    last_good: Option<&T>,
) -> Option<Rc<BackendError>> {
    match (landed, last_good) {
        (Some(Err(error)), Some(_)) if !error.is_not_found() => Some(error.clone()),
        _ => None,
    }
}
