use fgbudget_webui_provider_backend::{Api, SessionState};

/// A payment and its Undo address the budget that supplied the register row.
pub(crate) fn budget_key(api: Api) -> Option<(String, String)> {
    match api.session() {
        SessionState::SignedIn(session) => Some((session.user.id, session.budget?.id)),
        _ => None,
    }
}
