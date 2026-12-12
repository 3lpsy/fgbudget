use std::sync::Arc;

use fgbudget_mail::{Message, Outcome, ReceiptWish, Wish};
use fgbudget_mail_read::{ModelReader, Reading};
use fgbudget_open_budgets::Registry;
use fgbudget_orm::DbConnection;
use fgbudget_queries::list_synced_files;
use fgbudget_receipts::message::SenderPolicy;
use fgbudget_receipts::store::Store;
use tokio::sync::{Mutex, MutexGuard, mpsc};

use crate::decide::Decided;
use crate::{MailIntakeError, MailSettings};

/// The bucket mail arrives in and who may send it.
pub struct Inbound {
    pub store: Store,
    pub policy: SenderPolicy,
}

/// Received mail for one server: the store it takes mail from, the model it may read with,
/// and the one lock every write to a message takes.
pub struct Mail {
    pub(crate) db: DbConnection,
    pub(crate) budgets: Arc<Registry>,
    pub(crate) inbound: Option<Inbound>,
    pub(crate) reader: Option<ModelReader>,
    pub(crate) settings: MailSettings,
    pub(crate) reference: Option<fgbudget_reference::ContextSource>,
    pub(crate) categorization: Option<Arc<fgbudget_inbox::Inbox>>,
    budget_file: Option<String>,
    address: Option<String>,
    // Model readings happen outside it; deciding, writing to the budget and settling inside.
    writes: Mutex<()>,
    wishes: mpsc::Sender<Wish>,
}

impl Mail {
    /// The service and the receiving end of its wishes, which the server drains.
    pub fn new(
        db: DbConnection,
        budgets: Arc<Registry>,
        settings: MailSettings,
        inbound: Option<Inbound>,
        reader: Option<ModelReader>,
    ) -> (Self, mpsc::Receiver<Wish>) {
        let (wishes, received) = mpsc::channel(128);
        let mail = Self {
            db,
            budgets,
            inbound,
            reader,
            settings,
            reference: None,
            categorization: None,
            budget_file: None,
            address: None,
            writes: Mutex::new(()),
            wishes,
        };
        (mail, received)
    }

    /// The budget mail goes to, and the address shown for it.
    pub fn with_target(mut self, budget_file: Option<String>, address: Option<String>) -> Self {
        self.budget_file = budget_file;
        self.address = address;
        self
    }

    pub fn with_reference(mut self, reference: Option<fgbudget_reference::ContextSource>) -> Self {
        self.reference = reference;
        self
    }

    pub fn is_model_on(&self) -> bool {
        self.reader.is_some()
    }

    /// Whether mail arrives from an inbound store.
    pub fn is_receiving(&self) -> bool {
        self.inbound.is_some()
    }

    pub fn with_categorization(mut self, inbox: Arc<fgbudget_inbox::Inbox>) -> Self {
        self.categorization = Some(inbox);
        self
    }

    pub fn settings(&self) -> &MailSettings {
        &self.settings
    }

    /// Whether this budget receives mail from the inbound store, and its configured address.
    pub async fn forwarding_for(
        &self,
        file_id: &str,
    ) -> Result<(bool, Option<String>), MailIntakeError> {
        let is_target = self.target_file().await?.as_deref() == Some(file_id);
        Ok((
            is_target && self.inbound.is_some(),
            self.address.clone().filter(|_| is_target),
        ))
    }

    /// The budget file arriving mail goes to: the configured one, or the only one there is.
    pub async fn target_file(&self) -> Result<Option<String>, MailIntakeError> {
        if let Some(id) = &self.budget_file {
            return Ok(Some(id.clone()));
        }
        let mut files = list_synced_files(&self.db).await?;
        Ok(match files.len() {
            1 => files.pop().map(|file| file.id),
            _ => None,
        })
    }

    pub(crate) async fn writing(&self) -> MutexGuard<'_, ()> {
        self.writes.lock().await
    }

    // The periodic scan also delivers a wakeup that did not fit or arrived during shutdown.
    pub(crate) fn wish(&self, wish: Wish) {
        let _ = self.wishes.try_send(wish);
    }

    /// Once a message is written as tied to a transaction: the proposal it asks for, and the
    /// split by its lines when they add up to the transaction.
    pub(crate) fn follow(&self, message: &Message, reading: &Reading, decided: Decided) {
        if let Some(wish) = decided.wish {
            self.wish(Wish::Proposal(wish));
        }
        let (Outcome::Matched { transaction_id } | Outcome::Created { transaction_id }) =
            decided.outcome
        else {
            return;
        };
        if reading.is_itemized() {
            self.wish(Wish::Receipt(ReceiptWish {
                file_id: message.file_id.clone(),
                mail_id: message.id.clone(),
                transaction_id,
            }));
        }
    }
}
