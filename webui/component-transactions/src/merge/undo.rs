use fgbudget_webui_model::{Id, SplitApart, Transaction};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::{Api, ToastAction};

/// Names a transaction in a sentence: its payee and amount, or the amount alone.
fn named(transaction: &Transaction) -> String {
    if transaction.payee_name.is_empty() {
        amount(transaction.amount)
    } else {
        format!("{} {}", transaction.payee_name, amount(transaction.amount))
    }
}

/// What the toast says after a split-apart: which transaction is back.
pub(crate) fn back_line(apart: &SplitApart) -> String {
    format!("Split apart: {} is back", named(&apart.restored))
}

/// What the toast says after a linked transfer came apart: both rows are there as before.
pub(crate) const UNLINKED: &str = "Split apart: two separate transactions again";

/// Says `said` with the Undo that splits `id` apart again: a merge or a link, the same call.
fn undo_toast(api: Api, id: Id, said: &'static str, is_link: bool) {
    let scope = crate::transfer::budget_key(api);
    let undo = ToastAction::new("Undo", move || {
        if scope.is_none() || scope != crate::transfer::budget_key(api) || !api.is_writer() {
            return;
        }
        let (backend, id) = (api.backend(), id.clone());
        api.run(
            async move { backend.split_apart(&id).await },
            move |apart| {
                if is_link {
                    api.toast(if apart.kept.is_some() {
                        UNLINKED
                    } else {
                        "Transfer undone. Original transaction restored"
                    });
                } else {
                    api.toast(back_line(&apart));
                }
            },
        );
    });
    api.offer(said, undo);
}

/// Says a merge into `kept_id` went through, with the Undo that splits it apart again.
pub fn merged_toast(api: Api, kept_id: Id) {
    undo_toast(api, kept_id, "Merged into one", false);
}

/// Says `id` and its other half were linked as one transfer, with the Undo that makes them
/// two transactions again.
pub fn linked_toast(api: Api, id: Id) {
    undo_toast(api, id, "Linked as one transfer", true);
}
