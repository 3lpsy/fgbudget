use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_model::{Date, Month, ProposalOrigin, ProposalRow};
use fgbudget_webui_money::amount;

/// Why a row is left as it is, in plain words.
pub fn skip_words(reason: &str) -> &'static str {
    match reason {
        "transfer" => "A transfer, left as it is",
        "split" => "Split, left as it is",
        "part" => "Part of a split, left as it is",
        "reconciled" => "Reconciled, left as it is",
        "closed_account" => "In a closed account, left as it is",
        "not_found" => "No longer there",
        "stale" => "Its old category or payee is gone",
        "wrong_kind" => "Not this kind of item",
        "no_suggestion" => "No sure suggestion",
        _ => "Left as it is",
    }
}

/// One side of a change: money when the field is money, else its words, or nothing.
pub fn side_words(text: Option<&str>, minor: Option<i64>) -> Option<String> {
    minor.map(amount).or_else(|| text.map(str::to_owned))
}

/// What a row is about. A row that names nothing known says so.
pub fn row_label(row: &ProposalRow) -> &str {
    if row.label.trim().is_empty() {
        "Missing"
    } else {
        &row.label
    }
}

/// A row's day as `Nov 12`, or its month as `November 2026`.
pub fn when_words(date: &str) -> String {
    if let Ok(day) = date.parse::<Date>() {
        day.short()
    } else if let Ok(month) = date.parse::<Month>() {
        month.title()
    } else {
        date.to_owned()
    }
}

/// A transaction's day and account on one line, whichever of them the row carries.
pub fn where_words(row: &ProposalRow) -> String {
    let when = row.date.as_deref().map(when_words);
    let parts = [when, row.account.clone()];
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// `and 12 more`, for the rows a stored preview does not keep.
pub fn more_words(more: u32) -> String {
    format!("and {more} more")
}

pub(crate) fn origin_icon(origin: ProposalOrigin) -> Icon {
    match origin {
        ProposalOrigin::Person => Icon::Users,
        ProposalOrigin::ApiKey => Icon::Key,
        ProposalOrigin::Assistant => Icon::Spark,
        ProposalOrigin::Mcp => Icon::Bolt,
        ProposalOrigin::Mail => Icon::Receipt,
        ProposalOrigin::Reference => Icon::List,
    }
}
