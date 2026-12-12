use fgbudget_webui_model::{Confidence, Date, Id, Suggested, SuggestionDraft, Transaction};

use crate::draft::Draft;

/// Where the question about one form stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Asked {
    /// Nobody has asked yet: the form shows no line.
    Idle,
    /// Asked for the first time: the line is kept free, so the answer moves nothing.
    Waiting,
    Answered(Suggested),
    /// Why there is no answer, in the server's sentence.
    Failed(String),
}

/// What the line under the category field says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Line {
    Waiting,
    /// A category came back. `can_use` offers it where the field holds another one.
    Category {
        text: String,
        is_sure: bool,
        can_use: bool,
    },
    /// The model answered without a category: its reason.
    Nothing(String),
    Failed(String),
}

/// Which call answers for the form: the saved transaction, or the form as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Request {
    Saved(Id),
    Draft(SuggestionDraft),
}

/// The question to send, or what the form lacks for one. A saved transaction is asked about
/// by its id until its payee or amount was changed in the form.
pub(crate) fn request_for(
    form: &Draft,
    saved: Option<&Transaction>,
    default_account: &str,
) -> Result<Request, &'static str> {
    if let Some(saved) = saved {
        let was = Draft::from_transaction(saved);
        if was.payee == form.payee && was.amount() == form.amount() {
            return Ok(Request::Saved(saved.id.clone()));
        }
    }
    let payee = form.payee.trim();
    if payee.is_empty() {
        return Err("Enter a payee first: the suggestion goes by it");
    }
    if form.pad.is_zero() {
        return Err("Enter an amount first");
    }
    let date: Date = form.date.parse().map_err(|_| "Choose a date first")?;
    let account_id = if form.account_id.is_empty() {
        default_account
    } else {
        form.account_id.as_str()
    };
    if account_id.is_empty() {
        return Err("Choose an account first");
    }
    Ok(Request::Draft(SuggestionDraft {
        payee_name: payee.to_owned(),
        amount: form.amount(),
        date,
        account_id: account_id.to_owned(),
        notes: form.notes.trim().to_owned(),
    }))
}

/// The category an answer puts in the field: only into an empty one, and only a category
/// the field offers. A choice the person made is never written over.
pub(crate) fn fill_for(suggested: &Suggested, chosen: &str, known: &[String]) -> Option<Id> {
    let id = suggested.category_id.as_ref()?;
    (chosen.is_empty() && known.contains(id)).then(|| id.clone())
}

/// What the line says for where the question stands, given the category the field holds.
pub(crate) fn line_for(asked: &Asked, chosen: &str, known: &[String]) -> Option<Line> {
    let suggested = match asked {
        Asked::Idle => return None,
        Asked::Waiting => return Some(Line::Waiting),
        Asked::Failed(why) => return Some(Line::Failed(why.clone())),
        Asked::Answered(suggested) => suggested,
    };
    let reason = suggested.reason.trim();
    let (Some(id), Some(name)) = (&suggested.category_id, &suggested.category_name) else {
        let reason = if reason.is_empty() {
            "The model named no category"
        } else {
            reason
        };
        return Some(Line::Nothing(reason.to_owned()));
    };
    let text = if reason.is_empty() {
        format!("Suggested: {name}.")
    } else {
        format!("Suggested: {name}. {reason}")
    };
    Some(Line::Category {
        text,
        is_sure: suggested.confidence == Confidence::High,
        can_use: chosen != id.as_str() && known.contains(id),
    })
}
