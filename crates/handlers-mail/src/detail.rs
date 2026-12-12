use fgbudget_actual_queries::{Transaction, transaction};
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_mail::{Message, State, attachments, find_message, find_rule, message_text};
use fgbudget_queries::list_merges_into;
use fgbudget_wire::{MailAttachmentData, MailCandidateData, MailDetailData, MailLineData};
use fgbudget_wire_meta::ApiError;

use super::data::{mail_error, message_data};

/// A message of the scope's budget, or 404.
pub(crate) async fn message(
    state: &AppState,
    scope: &BudgetScope,
    id: &str,
) -> Result<Message, ApiError> {
    let found = find_message(&state.db, &scope.file().id, id)
        .await
        .map_err(mail_error)?;
    found.ok_or_else(|| ApiError::not_found("Message not found"))
}

// A transaction as a message's detail names it.
fn candidate(row: Transaction, lookup: &Lookup) -> MailCandidateData {
    let payee = row.payee.as_ref().and_then(|id| lookup.payees.get(id));
    MailCandidateData {
        transaction_id: row.id,
        date: row.date.to_string(),
        amount: row.amount,
        payee: payee.map(|payee| payee.name.clone()).or(row.imported_payee),
        account: row
            .account
            .as_deref()
            .and_then(|id| lookup.account_name(id)),
    }
}

/// One message in full: its text while kept, what was read, the transactions it could be
/// and whether what was made from it can still be taken back.
pub(crate) async fn detail(
    state: &AppState,
    scope: &BudgetScope,
    message: Message,
) -> Result<MailDetailData, ApiError> {
    let file_id = scope.file().id.clone();
    let text = message_text(&state.db, &message.id)
        .await
        .map_err(mail_error)?;
    let files = attachments(&state.db, &message.id)
        .await
        .map_err(mail_error)?;
    let rule = match &message.rule_id {
        Some(id) => find_rule(&state.db, &file_id, id)
            .await
            .map_err(mail_error)?,
        None => None,
    };
    let made = message
        .transaction_id
        .clone()
        .filter(|_| message.state == State::Created);
    let is_joined = match &made {
        Some(id) => !list_merges_into(&state.db, &file_id, id).await?.is_empty(),
        None => false,
    };
    let mut candidates = Vec::new();
    let (mut tied, mut is_undoable) = (None, false);
    if !message.candidates.is_empty() || message.transaction_id.is_some() {
        let mut budget = scope.read().await?;
        let live = budget.db().await?;
        let lookup = Lookup::load(live).await?;
        for id in &message.candidates {
            if let Some(row) = transaction(live, id).await.map_err(read_error)? {
                candidates.push(candidate(row, &lookup));
            }
        }
        if let Some(id) = &message.transaction_id {
            let row = transaction(live, id).await.map_err(read_error)?;
            if made.is_some() {
                is_undoable = !is_joined
                    && row
                        .as_ref()
                        .is_none_or(|row| row.imported_id.is_none() && !row.reconciled);
            }
            tied = row.map(|row| candidate(row, &lookup));
        }
    }
    let lines = message.reading.lines.iter().map(|line| MailLineData {
        text: line.text.clone(),
        amount: line.amount,
    });
    let lines = lines.collect();
    let attachments = files.into_iter().map(|file| MailAttachmentData {
        index: file.index,
        name: file.name,
        content_type: file.content_type,
        size: file.size,
        is_kept: file.is_kept,
    });
    Ok(MailDetailData {
        message: message_data(message),
        text,
        lines,
        attachments: attachments.collect(),
        candidates,
        transaction: tied,
        rule_name: rule.map(|rule| rule.name),
        is_undoable,
    })
}
