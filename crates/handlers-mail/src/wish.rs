use std::sync::Arc;

use chrono::Utc;
use fgbudget_activity_log::Actor as LogActor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::inbox_error;
use fgbudget_handlers::filing::{Proposer, log_created, proposal_error};
use fgbudget_inbox::{ReceiptFacts, ReceiptLineFacts};
use fgbudget_mail::{Message, State, Wish, find_message, set_proposal};
use fgbudget_orm::begin_write;
use fgbudget_proposals::{Draft, Origin};
use fgbudget_queries::{NewInboxItem, find_file, open_inbox_item};
use fgbudget_wire::ProposalActionData;
use fgbudget_wire_meta::ApiError;

use super::data::mail_error;

const NOTE: &str = "Mail analysis suggests a category for this transaction.";

enum Effect {
    Proposal(Draft, u32),
    Receipt(NewInboxItem),
    Finished,
}

// A message's reading as its `receipt` item shows it: lines as printed, a positive total.
fn receipt_facts(message: &Message) -> Option<ReceiptFacts> {
    let reading = &message.reading;
    let total = reading.amount.as_ref()?.value.checked_abs()?;
    let lines = reading.lines.iter().map(|line| ReceiptLineFacts {
        description: line.text.clone(),
        amount: line.amount,
    });
    Some(ReceiptFacts {
        receipt_id: message.id.clone(),
        merchant: reading
            .merchant
            .as_ref()
            .map(|found| found.value.clone())
            .unwrap_or_default(),
        reference: reading
            .order_number
            .as_ref()
            .map(|found| found.value.clone()),
        lines: lines.collect(),
        total,
    })
}

async fn effect(state: &AppState, wish: &Wish, message: &Message) -> Result<Effect, ApiError> {
    let (file_id, _, transaction_id) = wish.key();
    match wish {
        Wish::Proposal(w) => {
            if !state.proposals.settings().enabled {
                return Ok(Effect::Finished);
            }
            let Some(budget) = find_file(&state.db, file_id).await?.filter(|f| !f.deleted) else {
                return Ok(Effect::Finished);
            };
            let scope = BudgetScope::for_server(
                Arc::clone(&state.budgets),
                state.db.clone(),
                Arc::clone(&state.scope),
                budget,
            );
            let action = ProposalActionData::SetCategory {
                transaction_ids: vec![transaction_id.to_owned()],
                category_id: Some(w.category_id.clone()),
            };
            let proposer = Proposer {
                origin: Origin::Mail,
                origin_ref: Some(w.mail_id.clone()),
                user_id: None,
                actor: LogActor::Mail,
            };
            let prepared = state
                .filing
                .prepare(state, &scope, &action, &proposer, NOTE.to_owned());
            match prepared.await {
                Ok((draft, affected)) => Ok(Effect::Proposal(draft, affected)),
                // The transaction disappeared or this category no longer changes it.
                Err(error) if matches!(error.status(), 400 | 404 | 409) => Ok(Effect::Finished),
                Err(error) => Err(error),
            }
        }
        Wish::Receipt(_) => {
            let Some(worker) = &state.bridge else {
                return Err(ApiError::unavailable("The mail worker is unavailable"));
            };
            let Some(facts) = receipt_facts(message).filter(|_| message.reading.is_itemized())
            else {
                return Ok(Effect::Finished);
            };
            match worker
                .inbox()
                .prepare_receipt(file_id, transaction_id, facts, Utc::now())
                .await
                .map_err(inbox_error)
            {
                Ok(item) => Ok(Effect::Receipt(item)),
                Err(error) if error.status() == 404 => Ok(Effect::Finished),
                Err(error) => Err(error),
            }
        }
    }
}

/// A stale notification has no effect. A filing error rolls back the claim for retry.
pub async fn file_wish(state: &AppState, wish: Wish) -> Result<(), ApiError> {
    let (file, id, transaction) = wish.key();
    let Some(message) = find_message(&state.db, file, id)
        .await
        .map_err(mail_error)?
    else {
        return Ok(());
    };
    if !matches!(message.state, State::Matched | State::Created)
        || message.transaction_id.as_deref() != Some(transaction)
    {
        return Ok(());
    }
    let pending = match &wish {
        Wish::Proposal(w) => {
            message.pending_proposal
                && message.proposal_id.is_none()
                && message.choice.category_id.as_ref() == Some(&w.category_id)
        }
        Wish::Receipt(_) => message.pending_receipt,
    };
    if !pending {
        return Ok(());
    }
    let effect = effect(state, &wish, &message).await?;
    let write = begin_write(&state.db).await?;
    if !wish
        .claim(&write, message.updated_at)
        .await
        .map_err(mail_error)?
    {
        return Ok(());
    }
    let now = Utc::now();
    let filed = match effect {
        Effect::Proposal(draft, affected) => {
            let stored = state
                .proposals
                .create_on(&write, draft, now)
                .await
                .map_err(proposal_error)?;
            set_proposal(&write, file, id, &stored.id, now)
                .await
                .map_err(mail_error)?;
            Some((stored, affected))
        }
        Effect::Receipt(item) => {
            open_inbox_item(&write, item, now).await?;
            None
        }
        Effect::Finished => None,
    };
    write.commit().await?;
    if let Some((stored, affected)) = filed {
        log_created(state, &stored, LogActor::Mail, affected, now).await;
    }
    Ok(())
}

/// The same delivery path serves prompt notifications and a scan after restart or failure.
pub async fn deliver(state: &AppState, wish: Wish) {
    let (budget, id, _) = wish.key();
    let span = tracing::info_span!("mail_followup", budget_id = %budget, mail_id = %id);
    use tracing::Instrument;
    async {
        if let Err(error) = file_wish(state, wish).await {
            tracing::warn!(status = error.status(), "mail follow-up will be retried");
        }
    }
    .instrument(span)
    .await;
}

pub async fn recover(state: &AppState) {
    let mut after = String::new();
    loop {
        match fgbudget_mail::pending_wishes(&state.db, &after).await {
            Ok(batch) => {
                let Some(last) = batch.last() else {
                    return;
                };
                after = last.key().1.to_owned();
                for wish in batch {
                    deliver(state, wish).await;
                }
            }
            Err(error) => {
                tracing::warn!(%error, "pending mail follow-ups could not be read");
                return;
            }
        }
    }
}
