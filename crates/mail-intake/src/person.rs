use chrono::{DateTime, Utc};
use fgbudget_actual_queries::transaction;
use fgbudget_changes::delete_transaction;
use fgbudget_mail::{
    Message, Outcome, Reason, Settled, State, find_message, mail_account, settle, spoken_for,
};
use fgbudget_queries::{close_message_receipts, list_merges_into};
use fgbudget_writes::{apply_changes, live_file, local_day, millis_of};

use crate::decide::{Decided, Made, create, details_text, payee_names};
use crate::{Mail, MailIntakeError, ProposalWish};

impl Mail {
    pub(crate) async fn open_message(
        &self,
        file_id: &str,
        id: &str,
    ) -> Result<Message, MailIntakeError> {
        find_message(&self.db, file_id, id)
            .await?
            .ok_or(MailIntakeError::NotFound)
    }

    /// Ties a message to a transaction a person picked. A rule's category that differs is
    /// proposed, never written.
    pub async fn assign(
        &self,
        file_id: &str,
        id: &str,
        transaction_id: &str,
        at: DateTime<Utc>,
    ) -> Result<Message, MailIntakeError> {
        let _writing = self.writing().await;
        let message = self.open_message(file_id, id).await?;
        if matches!(message.state, State::Created) {
            return Err(MailIntakeError::Conflict(
                "A transaction was made from this message; undo it first",
            ));
        }
        if spoken_for(&self.db, file_id)
            .await?
            .contains(transaction_id)
            && message.transaction_id.as_deref() != Some(transaction_id)
        {
            return Err(MailIntakeError::Conflict(
                "Another message is tied to that transaction",
            ));
        }
        let (file, lease_id) = live_file(&self.db, file_id).await?;
        let row = {
            let mut lease = self.budgets.lock(&lease_id).await;
            let budget = lease.budget(&file, millis_of(at)).await?;
            transaction(budget.db(), transaction_id).await?
        };
        let row = row
            .filter(|row| !row.is_child)
            .ok_or(MailIntakeError::NotFound)?;
        let wish = message.choice.category_id.clone().filter(|wanted| {
            !row.is_parent && !row.reconciled && row.category.as_deref() != Some(wanted)
        });
        let decided = Decided {
            outcome: Outcome::Matched {
                transaction_id: transaction_id.to_owned(),
            },
            wish: wish.map(|category_id| ProposalWish {
                file_id: file_id.to_owned(),
                mail_id: id.to_owned(),
                transaction_id: transaction_id.to_owned(),
                category_id,
            }),
            details: Some((
                transaction_id.to_owned(),
                details_text(&message, &message.reading),
            )),
        };
        let settled = self.settle_person(&message, decided, at).await?;
        // A split offered on the transaction it was tied to before is no longer about it.
        let ids = [id.to_owned()];
        close_message_receipts(&self.db, file_id, &ids, Some(transaction_id), at).await?;
        Ok(settled)
    }

    /// Makes the transaction a waiting message is about, as a person asked.
    pub async fn create_for(
        &self,
        file_id: &str,
        id: &str,
        at: DateTime<Utc>,
    ) -> Result<Message, MailIntakeError> {
        let _writing = self.writing().await;
        let message = self.open_message(file_id, id).await?;
        if !message.state.is_open() {
            return Err(MailIntakeError::Conflict(
                "Only a waiting message can be made into a transaction",
            ));
        }
        let amount = message.reading.amount.as_ref().map(|found| found.value);
        let amount = amount.ok_or(MailIntakeError::Conflict(
            "Give the message an amount first",
        ))?;
        let account = match message.choice.account_id.clone() {
            Some(account) => Some(account),
            None => mail_account(&self.db, file_id).await?,
        };
        let account = account.ok_or(MailIntakeError::Conflict("Choose an account for it first"))?;
        let mut reading = message.reading.clone();
        reading.settle_date(local_day(self.settings.timezone, message.received_at));
        let (file, lease_id) = live_file(&self.db, file_id).await?;
        let mut lease = self.budgets.lock(&lease_id).await;
        let names = {
            let budget = lease.budget(&file, millis_of(at)).await?;
            payee_names(budget.db()).await?
        };
        let made = Made {
            account,
            amount,
            reading: &reading,
            choice: &message.choice,
            names: &names,
        };
        let transaction_id = create(&mut lease, &file, (at, self.settings.timezone), made).await?;
        drop(lease);
        let decided = Decided {
            outcome: Outcome::Created {
                transaction_id: transaction_id.clone(),
            },
            wish: None,
            details: Some((transaction_id, details_text(&message, &reading))),
        };
        self.settle_person(&message, decided, at).await
    }

    /// Takes back a transaction made from a message while the bank's row has not joined it.
    pub async fn undo(
        &self,
        file_id: &str,
        id: &str,
        at: DateTime<Utc>,
    ) -> Result<Message, MailIntakeError> {
        let _writing = self.writing().await;
        let message = self.open_message(file_id, id).await?;
        let transaction_id = match (&message.state, &message.transaction_id) {
            (State::Created, Some(transaction_id)) => transaction_id.clone(),
            _ => {
                return Err(MailIntakeError::Conflict(
                    "Nothing made from this message can be taken back",
                ));
            }
        };
        if !list_merges_into(&self.db, file_id, &transaction_id)
            .await?
            .is_empty()
        {
            return Err(MailIntakeError::Conflict(
                "The bank's transaction has joined it; split it apart first",
            ));
        }
        let (file, lease_id) = live_file(&self.db, file_id).await?;
        let millis = millis_of(at);
        let mut lease = self.budgets.lock(&lease_id).await;
        let changes = {
            let budget = lease.budget(&file, millis).await?;
            match transaction(budget.db(), &transaction_id).await? {
                Some(row) if row.imported_id.is_some() || row.reconciled => {
                    return Err(MailIntakeError::Conflict(
                        "The bank's transaction has joined it; it stays",
                    ));
                }
                Some(_) => delete_transaction(budget.db(), &transaction_id).await?,
                // Deleted elsewhere already: only the message changes.
                None => Vec::new(),
            }
        };
        apply_changes(&mut lease, &file, &changes, millis).await?;
        drop(lease);
        let undone = Outcome::Attention {
            reason: Reason::Undone,
            candidates: Vec::new(),
            attempts: 0,
        };
        tracing::info!(budget_id = %file_id, mail_id = %id, transaction_id = %transaction_id, "transaction made from mail taken back");
        self.settle_person(&message, Decided::only(undone), at)
            .await
    }

    // The write lock is held.
    pub(crate) async fn settle_person(
        &self,
        message: &Message,
        decided: Decided,
        at: DateTime<Utc>,
    ) -> Result<Message, MailIntakeError> {
        let settled = Settled {
            reading: &message.reading,
            choice: &message.choice,
            rule_id: message.rule_id.as_deref(),
            outcome: decided.outcome.clone(),
            pending_proposal: decided.wish.is_some() && message.proposal_id.is_none(),
        };
        let key = (
            message.file_id.as_str(),
            message.id.as_str(),
            message.updated_at,
        );
        if !settle(&self.db, key, settled, at).await? {
            return Err(MailIntakeError::Conflict(
                "The message changed meanwhile; look again",
            ));
        }
        if let Some((transaction_id, text)) = &decided.details {
            fgbudget_mail::fill_details(&self.db, &message.file_id, transaction_id, text, at)
                .await?;
        }
        self.follow(message, &message.reading, decided);
        self.open_message(&message.file_id, &message.id).await
    }
}
