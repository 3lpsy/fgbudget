use chrono::{DateTime, Utc};
use fgbudget_actual_queries::{category_groups, transaction};
use fgbudget_changes::{TransactionEdit, edit_transaction};
use fgbudget_mail::{Choice, Message, Outcome, Reason, spoken_for};
use fgbudget_mail_read::Reading;
use fgbudget_queries::rejected_receipt_transactions;
use fgbudget_receipts::extract::Receipt;
use fgbudget_receipts::matching::{clearly_best, rank};
use fgbudget_writes::{apply_changes, live_file, millis_of, now_of};

use super::{candidates, details_text, payee_names};
use crate::{Mail, MailIntakeError, ProposalWish};

/// The most candidates a message that matched several keeps.
const MAX_KEPT_CANDIDATES: usize = 5;

/// What deciding came to: the outcome, and what follows it once it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Decided {
    pub outcome: Outcome,
    pub wish: Option<ProposalWish>,
    /// A transaction and the details text it is given when it has none.
    pub details: Option<(String, String)>,
}

impl Decided {
    pub(crate) fn only(outcome: Outcome) -> Self {
        Self {
            outcome,
            wish: None,
            details: None,
        }
    }
}

// The reading as the receipt ranking takes it: a purchase is a positive total.
fn receipt_of(reading: &Reading, amount: i64) -> Receipt {
    Receipt {
        merchant: reading
            .merchant
            .as_ref()
            .map(|found| found.value.clone())
            .unwrap_or_default(),
        purchased_on: reading.date.as_ref().map(|found| found.value),
        currency: "USD".to_owned(),
        total_minor: -amount,
        tax_minor: None,
        tip_minor: None,
        payment_last4: None,
        order_id: None,
        lines: Vec::new(),
    }
}

impl Mail {
    /// Matches a message read to its amount against the budget, or leaves it for review,
    /// under the budget's lease. The write lock is held.
    pub(crate) async fn decide(
        &self,
        message: &Message,
        reading: &Reading,
        amount: i64,
        choice: &Choice,
        auto_apply: bool,
        at: DateTime<Utc>,
    ) -> Result<Decided, MailIntakeError> {
        let file_id = message.file_id.as_str();
        let (file, id) = live_file(&self.db, file_id).await?;
        let mut spoken = spoken_for(&self.db, file_id).await?;
        if let Some(own) = &message.transaction_id {
            spoken.remove(own);
        }
        // A transaction a person said this message is not about is never its match again.
        spoken.extend(rejected_receipt_transactions(&self.db, file_id, &message.id).await?);
        let millis = millis_of(at);
        let mut lease = self.budgets.lock(&id).await;
        let ranked = {
            let budget = lease.budget(&file, millis).await?;
            let names = payee_names(budget.db()).await?;
            let found = candidates(
                budget.db(),
                (amount, reading),
                &spoken,
                &names,
                &self.settings,
            )
            .await?;
            rank(
                &receipt_of(reading, amount),
                &found,
                &self.settings.matching,
            )
        };
        let text = details_text(message, reading);
        if let Some(best) = clearly_best(&ranked) {
            let transaction_id = best.id.clone();
            let budget = lease.budget(&file, millis).await?;
            let row = transaction(budget.db(), &transaction_id).await?;
            let mut wish = choice.category_id.clone().filter(|wanted| {
                row.as_ref().is_some_and(|row| {
                    !row.is_parent && !row.reconciled && row.category.as_deref() != Some(wanted)
                })
            });
            if auto_apply && let (Some(category), Some(row)) = (&wish, &row) {
                let visible = category_groups(budget.db()).await?.iter().any(|group| {
                    !group.hidden
                        && group.categories.iter().any(|found| {
                            found.id == *category
                                && !found.hidden
                                && (amount >= 0 || !group.is_income)
                        })
                });
                if visible
                    && row.category.is_none()
                    && !row.is_child
                    && row.transfer_id.is_none()
                    && row.transfer_account.is_none()
                {
                    let now = now_of(self.settings.timezone, at).map_err(|_| {
                        MailIntakeError::Invalid("the clock is outside the calendar")
                    })?;
                    let edit = TransactionEdit {
                        category: Some(Some(category.clone())),
                        ..Default::default()
                    };
                    let changes =
                        edit_transaction(budget.db(), now, &transaction_id, &edit).await?;
                    apply_changes(&mut lease, &file, &changes, millis).await?;
                    wish = None;
                }
            }
            let wish = wish.map(|category_id| ProposalWish {
                file_id: file_id.to_owned(),
                mail_id: message.id.clone(),
                transaction_id: transaction_id.clone(),
                category_id,
            });
            return Ok(Decided {
                outcome: Outcome::Matched {
                    transaction_id: transaction_id.clone(),
                },
                wish,
                details: Some((transaction_id, text)),
            });
        }
        if !ranked.is_empty() {
            let candidates = ranked
                .iter()
                .take(MAX_KEPT_CANDIDATES)
                .map(|ranked| ranked.id.clone());
            let several = Outcome::Attention {
                reason: Reason::SeveralMatches,
                candidates: candidates.collect(),
                attempts: 0,
            };
            return Ok(Decided::only(several));
        }
        Ok(Decided::only(Outcome::Attention {
            reason: Reason::NoMatch,
            candidates: Vec::new(),
            attempts: 0,
        }))
    }
}
