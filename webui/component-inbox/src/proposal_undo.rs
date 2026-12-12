use fgbudget_webui_model::{Backend, BackendError, ProposalUndo, take_back};
use fgbudget_webui_provider_backend::{Api, ToastAction};

/// Takes back what was applied, newest first, and says so.
pub fn proposal_undo_toast(api: Api, said: impl Into<String>, undo: Vec<ProposalUndo>) {
    if undo.is_empty() {
        api.toast(said);
        return;
    }
    let action = ToastAction::new("Undo", move || undo_proposal(api, undo.clone()));
    api.offer(said, action);
}

/// What a stopped undo left, oldest first, and the refusal that stopped it.
pub(crate) type Left = Option<(Vec<ProposalUndo>, BackendError)>;

/// Takes the changes back newest first, up to the first refusal. A lost session is an error;
/// any other refusal hands back what is left, so it can be tried again.
pub(crate) async fn take_back_all(
    backend: &dyn Backend,
    undo: Vec<ProposalUndo>,
) -> Result<Left, BackendError> {
    let mut left = undo;
    while let Some(one) = left.pop() {
        match take_back(backend, one.clone()).await {
            Ok(()) => {}
            Err(BackendError::Unauthenticated) => return Err(BackendError::Unauthenticated),
            Err(error) => {
                left.push(one);
                return Ok(Some((left, error)));
            }
        }
    }
    Ok(None)
}

/// Stopped part-way, it says how far it got and offers the rest again, since the toast's
/// Undo was spent with the press; what did change is reloaded.
fn undo_proposal(api: Api, undo: Vec<ProposalUndo>) {
    let (backend, total) = (api.backend(), undo.len());
    api.run(
        async move { take_back_all(&*backend, undo).await },
        move |stopped| {
            let Some((left, error)) = stopped else {
                return api.toast("Undone");
            };
            let said = format!("{} of {total} undone: {error}", total - left.len());
            let again = move || undo_proposal(api, left.clone());
            api.offer(said, ToastAction::new("Undo", again));
        },
    );
}
