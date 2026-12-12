use fgbudget_actual_math::MathError;
use fgbudget_actual_queries::QueryError as ReadError;
use fgbudget_changes::ChangeError;
use fgbudget_inbox::InboxError;
use fgbudget_merge::MergeError;
use fgbudget_open_budgets::RegistryError;
use fgbudget_wire_meta::ApiError;

/// A failed read of a budget. A broken rule names the rule, which holds nothing of the request.
pub fn read_error(error: ReadError) -> ApiError {
    match error {
        ReadError::Invalid(rule) => ApiError::invalid(rule),
        ReadError::Unsupported(why) => ApiError::conflict(why),
        ReadError::Db(error) => error.into(),
        // Entered amounts can each be in range and still add up past it: the budget's state,
        // which the next edit can mend, not a server fault.
        ReadError::Math(MathError::OutOfRange { .. }) => {
            ApiError::conflict("The budget's amounts add up past what an Actual client computes")
        }
        other => {
            tracing::error!(error = %other, "a budget could not be read");
            ApiError::panic("Internal server error")
        }
    }
}

/// Why a change was not built: a broken rule is 400, a missing row 404, and what the budget's
/// state forbids 409.
pub fn change_error(error: ChangeError) -> ApiError {
    match error {
        ChangeError::Invalid(rule) => ApiError::invalid(rule),
        ChangeError::NotFound(what) => ApiError::not_found(not_found_words(what)),
        ChangeError::Refused(why) => ApiError::conflict(why),
        ChangeError::Query(error) => read_error(error),
        ChangeError::Db(error) => error.into(),
    }
}

// "category group" reads as a sentence: "Category group not found".
pub fn not_found_words(what: &str) -> String {
    let mut letters = what.chars();
    let first = letters
        .next()
        .map(|letter| letter.to_uppercase().collect::<String>());
    format!(
        "{}{} not found",
        first.unwrap_or_default(),
        letters.as_str()
    )
}

/// A budget the registry could not hand over. Only a reset file is the caller's to mend.
pub fn registry_error(error: &RegistryError) -> ApiError {
    if let Some(why) = error.clock_ahead() {
        return ApiError::conflict(why);
    }
    if matches!(error, RegistryError::NeedsUpload) {
        return ApiError::conflict("This budget was reset: upload it again from an Actual client");
    }
    tracing::error!(error = %error, "the budget could not be used");
    ApiError::panic("Internal server error")
}

pub fn inbox_error(error: InboxError) -> ApiError {
    match error {
        InboxError::Invalid(rule) => ApiError::invalid(rule),
        InboxError::Mismatch => ApiError::invalid("That answer does not fit this item"),
        InboxError::NotFound(what) => ApiError::not_found(not_found_words(what)),
        InboxError::Query(error) => error.into(),
        InboxError::Budget(error) => read_error(error),
        InboxError::Registry(error) => registry_error(&error),
        InboxError::Merge(error) => merge_error(error),
        other => {
            tracing::error!(error = %other, "the inbox failed");
            ApiError::panic("Internal server error")
        }
    }
}

/// Why nothing was merged or split apart: a broken rule is 400, a missing row or merge 404,
/// and what the budget's state forbids (a reconciled row, a closed account) 409.
pub fn merge_error(error: MergeError) -> ApiError {
    match error {
        MergeError::Refused(refusal) if refusal.is_conflict() => {
            ApiError::conflict(sentence(&refusal.to_string()))
        }
        MergeError::Refused(refusal) => ApiError::invalid(sentence(&refusal.to_string())),
        MergeError::Invalid(rule) => ApiError::invalid(rule),
        MergeError::NotFound(what) => ApiError::not_found(not_found_words(what)),
        MergeError::Conflict(why) => ApiError::conflict(sentence(why)),
        MergeError::Query(error) => error.into(),
        MergeError::Registry(error) => registry_error(&error),
        MergeError::Budget(error) => read_error(error),
        MergeError::Change(error) => change_error(error),
        MergeError::Snapshot => {
            tracing::error!("a merge record could not be read or written");
            ApiError::panic("Internal server error")
        }
    }
}

// The services word their rules as clauses; a person reads a sentence.
fn sentence(rule: &str) -> String {
    let mut letters = rule.chars();
    let first = letters
        .next()
        .map(|letter| letter.to_uppercase().to_string());
    format!("{}{}", first.unwrap_or_default(), letters.as_str())
}
