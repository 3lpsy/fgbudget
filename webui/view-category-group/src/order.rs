//! Where the group goes when it is moved one step. The server takes "before this one, or
//! last". The Categories page steps its rows the same way.

/// The `before` to send so that `id` moves one step up or down among the groups shown.
/// `all` is every expense group in the server's order, `shown` the ones a list shows; a
/// hidden group between two shown ones is passed over. `None` when there is nowhere to go.
pub(crate) fn step(
    all: &[String],
    shown: &[String],
    id: &str,
    is_up: bool,
) -> Option<Option<String>> {
    let at = shown.iter().position(|one| one == id)?;
    if is_up {
        let above = shown.get(at.checked_sub(1)?)?;
        return Some(Some(above.clone()));
    }
    let below = shown.get(at + 1)?;
    let after = all.iter().position(|one| one == below)? + 1;
    let next = all.get(after..)?.iter().find(|one| *one != id);
    Some(next.cloned())
}

/// Whether `id` has a step to take that way.
pub(crate) fn is_step_possible(shown: &[String], id: &str, is_up: bool) -> bool {
    match shown.iter().position(|one| one == id) {
        Some(at) if is_up => at > 0,
        Some(at) => at + 1 < shown.len(),
        None => false,
    }
}
