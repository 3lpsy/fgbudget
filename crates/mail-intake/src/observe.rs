use fgbudget_mail::{Message, Outcome};
use fgbudget_mail_read::{ModelReader, ReadError};

pub(crate) fn skipped(message: &Message, model: Option<&ModelReader>, reason: &'static str) {
    tracing::info!(budget_id = %message.file_id, mail_id = %message.id,
        model = model.map(ModelReader::model), reason, "mail model skipped");
}

pub(crate) fn started(message: &Message, model: &ModelReader, attempt: u32) {
    tracing::info!(budget_id = %message.file_id, mail_id = %message.id,
        model = model.model(), attempt, "mail model reading started");
}

pub(crate) fn finished<T>(
    message: &Message,
    model: &ModelReader,
    attempt: u32,
    answer: &Result<T, ReadError>,
) {
    let outcome = match answer {
        Ok(_) => "answered",
        Err(error) if error.is_outage() => "outage",
        Err(_) => "failed",
    };
    tracing::info!(budget_id = %message.file_id, mail_id = %message.id,
        model = model.model(), attempt, outcome, "mail model reading finished");
}

pub(crate) fn probe(message: &Message, model: &ModelReader, outcome: &'static str) {
    tracing::info!(budget_id = %message.file_id, mail_id = %message.id,
        model = model.model(), outcome, "mail model health probe");
}

pub(crate) fn settled(message: &Message, outcome: &Outcome) {
    let (state, reason, candidates) = match outcome {
        Outcome::Pending { .. } => ("pending", None, 0),
        Outcome::Matched { .. } => ("matched", None, 1),
        Outcome::Created { .. } => ("created", None, 0),
        Outcome::Attention {
            reason, candidates, ..
        } => ("attention", Some(reason.as_str()), candidates.len()),
        Outcome::Ignored { .. } => ("ignored", None, 0),
    };
    tracing::info!(budget_id = %message.file_id, mail_id = %message.id,
        state, reason, candidates, "mail processing settled");
}
