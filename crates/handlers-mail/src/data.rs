use std::sync::Arc;

use chrono::{DateTime, SecondsFormat, Utc};
use fgbudget_auth::Actor;
use fgbudget_mail::{IgnoredBy, MailError, Message, Reason, State};
use fgbudget_mail_intake::{Mail, MailIntakeError};
use fgbudget_mail_read::Source;
use fgbudget_wire::{MailIgnoredBy, MailMessageData, MailReason, MailSource, MailState};
use fgbudget_wire_meta::ApiError;

use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::{change_error, read_error, registry_error};

/// The mail service, or none while the feature is off.
pub fn service(state: &AppState) -> Option<&Arc<Mail>> {
    state.bridge.as_ref().and_then(|worker| worker.mail())
}

/// Refuses an action while received mail is off. Reads answer empty instead.
pub fn ensure_enabled(state: &AppState) -> Result<&Arc<Mail>, ApiError> {
    service(state).ok_or_else(|| ApiError::feature_disabled("Received mail is off on this server"))
}

/// What can write to a budget from mail is a signed-in person's, never an API key's.
pub(crate) fn ensure_person(actor: &Actor) -> Result<(), ApiError> {
    if actor.is_session() || actor.is_mcp_budget_manager() {
        Ok(())
    } else {
        Err(ApiError::unauthorized(
            "Sign in to act on received mail; an API key cannot",
        ))
    }
}

pub fn mail_error(error: MailError) -> ApiError {
    match error {
        MailError::Invalid(rule) => ApiError::invalid(rule),
        MailError::Rule(error) => ApiError::invalid(error.to_string()),
        MailError::TooManyRules(most) => {
            ApiError::conflict(format!("A budget has at most {most} mail rules"))
        }
        MailError::Db(error) => error.into(),
        MailError::Query(error) => error.into(),
        other => {
            tracing::error!(error = %other, "received mail could not be read");
            ApiError::panic("Internal server error")
        }
    }
}

pub(crate) fn intake_error(error: MailIntakeError) -> ApiError {
    match error {
        MailIntakeError::Invalid(rule) => ApiError::invalid(rule),
        MailIntakeError::NotFound => ApiError::not_found("Message not found"),
        MailIntakeError::Conflict(why) => ApiError::conflict(why),
        MailIntakeError::Mail(error) => mail_error(error),
        MailIntakeError::Budget(error) => read_error(error),
        MailIntakeError::Change(error) => change_error(error),
        MailIntakeError::Registry(error) => registry_error(&error),
        MailIntakeError::Query(error) => error.into(),
        MailIntakeError::Store(error) => {
            tracing::warn!(error = %error, "the mail bucket could not be reached");
            ApiError::unavailable("The mail bucket could not be reached; try again later")
        }
    }
}

pub fn rfc3339(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub(crate) fn state_data(state: State) -> MailState {
    match state {
        State::Pending => MailState::Pending,
        State::Matched => MailState::Matched,
        State::Created => MailState::Created,
        State::Attention => MailState::Attention,
        State::Ignored => MailState::Ignored,
    }
}

pub(crate) fn state_of(state: MailState) -> State {
    match state {
        MailState::Pending => State::Pending,
        MailState::Matched => State::Matched,
        MailState::Created => State::Created,
        MailState::Attention => State::Attention,
        MailState::Ignored => State::Ignored,
    }
}

fn reason_data(reason: Reason) -> MailReason {
    match reason {
        Reason::NoAmount => MailReason::NoAmount,
        Reason::NoAccount => MailReason::NoAccount,
        Reason::NoMatch => MailReason::NoMatch,
        Reason::SeveralMatches => MailReason::SeveralMatches,
        Reason::ModelFailed => MailReason::ModelFailed,
        Reason::Undone => MailReason::Undone,
        Reason::NotAMatch => MailReason::NotAMatch,
    }
}

fn ignored_data(by: IgnoredBy) -> MailIgnoredBy {
    match by {
        IgnoredBy::Rule => MailIgnoredBy::Rule,
        IgnoredBy::Person => MailIgnoredBy::Person,
        IgnoredBy::Refused => MailIgnoredBy::Refused,
    }
}

fn source_data(source: Source) -> MailSource {
    match source {
        Source::Rule => MailSource::Rule,
        Source::Pattern => MailSource::Pattern,
        Source::Model => MailSource::Model,
        Source::Person => MailSource::Person,
    }
}

/// One message as a list shows it.
pub(crate) fn message_data(message: Message) -> MailMessageData {
    let reading = message.reading;
    MailMessageData {
        id: message.id,
        received_at: rfc3339(message.received_at),
        sender: message.sender,
        sender_name: message.sender_name,
        forwarder: message.forwarder,
        recipient: message.recipient,
        subject: message.subject,
        state: state_data(message.state),
        reason: message.reason.map(reason_data),
        ignored_by: message.ignored_by.map(ignored_data),
        merchant_by: reading.merchant.as_ref().map(|found| source_data(found.by)),
        amount_by: reading.amount.as_ref().map(|found| source_data(found.by)),
        date_by: reading.date.as_ref().map(|found| source_data(found.by)),
        merchant: reading.merchant.map(|found| found.value),
        amount: reading.amount.map(|found| found.value),
        date: reading
            .date
            .map(|found| found.value.format("%Y-%m-%d").to_string()),
        order_number: reading.order_number.map(|found| found.value),
        payee_id: message.choice.payee_id,
        category_id: message.choice.category_id,
        account_id: message.choice.account_id,
        transaction_id: message.transaction_id,
        proposal_id: message.proposal_id,
        rule_id: message.rule_id,
        attachments: message.attachment_count,
    }
}

/// One line of the activity log for an act on mail or details: ids only.
pub async fn log(
    state: &AppState,
    actor: &Actor,
    file_id: &str,
    (code, subject, mail_id): (&'static str, &str, Option<&str>),
) {
    let who = fgbudget_handlers::filing::actor_of(actor);
    let entry = fgbudget_activity_log::Entry::new(file_id, who, code, subject);
    let detail = serde_json::json!({ "mail_id": mail_id });
    let entry = entry.by(Some(&actor.user_id)).with_detail(detail);
    fgbudget_activity_log::record(&state.db, entry, Utc::now()).await;
}
