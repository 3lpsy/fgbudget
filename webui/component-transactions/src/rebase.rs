use std::rc::Rc;

use fgbudget_webui_model::{Backend, BackendError, Transaction};

use crate::draft::Draft;

impl Draft {
    /// The person's edits laid over the row as the server holds it now. A field left as it
    /// was opened takes the newer value, so a bank sync or another member's change survives.
    pub fn rebased(&self, opened: &Transaction, live: &Transaction) -> Self {
        let (base, mut out) = (Self::from_transaction(opened), Self::from_transaction(live));
        let is_flipped = self.flow != base.flow;
        if is_flipped || self.amount() != base.amount() {
            out.flow = self.flow;
            out.pad = self.pad.clone();
            out.is_receiving = self.is_receiving;
        }
        // A flipped kind clears the category and the parts, so they go with it.
        if is_flipped || self.category_id != base.category_id || self.splits != base.splits {
            out.category_id = self.category_id.clone();
            out.splits = self.splits.clone();
        }
        edited(&self.payee, &base.payee, &mut out.payee);
        edited(&self.account_id, &base.account_id, &mut out.account_id);
        edited(
            &self.to_account_id,
            &base.to_account_id,
            &mut out.to_account_id,
        );
        edited(&self.date, &base.date, &mut out.date);
        edited(&self.notes, &base.notes, &mut out.notes);
        if self.cleared != base.cleared {
            out.cleared = self.cleared;
        }
        out
    }
}

fn edited(mine: &str, was: &str, out: &mut String) {
    if mine != was {
        mine.clone_into(out);
    }
}

/// Saves an edit: reads the row again and sends the person's edits over it, so the sheet
/// never writes back a field it only showed.
pub(crate) async fn save_edit(
    backend: Rc<dyn Backend>,
    form: Draft,
    opened: Transaction,
    fallback: Option<String>,
) -> Result<Transaction, BackendError> {
    let live = backend.transaction(&opened.id).await?;
    let input = form
        .rebased(&opened, &live)
        .to_input(fallback.as_deref())
        .map_err(BackendError::invalid)?;
    backend.update_transaction(&opened.id, input).await
}
