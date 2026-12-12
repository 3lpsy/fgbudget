use std::rc::Rc;

use fgbudget_webui_model::BackendError;

use crate::flight::Flight;
use crate::state::{reload_error, resource_state};
use crate::{ResourceState, is_any_loading};

fn failed(error: BackendError) -> Result<u8, Rc<BackendError>> {
    Err(Rc::new(error))
}

#[test]
fn a_failed_reload_keeps_the_last_good_value_and_says_why() {
    let landed = failed(BackendError::Unavailable("offline".into()));
    assert!(matches!(
        resource_state(Some(&landed), Some(&7)),
        ResourceState::Ready(7)
    ));
    assert!(reload_error(Some(&landed), Some(&7)).is_some());
    assert!(matches!(
        resource_state(Some(&landed), None),
        ResourceState::Failed(_)
    ));
    assert!(reload_error(Some(&landed), None).is_none());
}

#[test]
fn not_found_beats_a_kept_value() {
    let landed = failed(BackendError::NotFound);
    assert!(matches!(
        resource_state(Some(&landed), Some(&7)),
        ResourceState::Failed(_)
    ));
    assert!(reload_error(Some(&landed), Some(&7)).is_none());
}

#[test]
fn a_pending_reload_shows_what_is_known() {
    assert!(matches!(
        resource_state::<u8>(None, None),
        ResourceState::Loading
    ));
    assert!(matches!(
        resource_state(None, Some(&7)),
        ResourceState::Ready(7)
    ));
    assert!(matches!(
        resource_state(Some(&Ok(8)), Some(&7)),
        ResourceState::Ready(8)
    ));
}

#[test]
fn a_fetch_counts_as_loading_until_it_lands_or_is_cancelled() {
    assert!(!is_any_loading());
    let (one, two) = (Flight::start(), Flight::start());
    drop(one);
    assert!(is_any_loading());
    drop(two);
    assert!(!is_any_loading());
}
