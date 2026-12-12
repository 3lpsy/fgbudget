//! The activity log in plain words: what was done, by whom and from where, and the ids,
//! kinds and counts an entry keeps.
use fgbudget_webui_model::{Activity, ActivityFilter, Member};
use serde_json::Value;

/// The kinds the log can be narrowed to: each action code and how the filter names it,
/// the proposals' first, then the recurring items', then the calls of connected tools.
pub(crate) const KIND_CHOICES: [(&str, &str); 12] = [
    ("", "Every kind"),
    ("proposal.created", "Proposed"),
    ("proposal.applied", "Approved"),
    ("proposal.rejected", "Rejected"),
    ("proposal.failed", "Failed to apply"),
    ("recurring.added", "Recurring item added"),
    ("recurring.changed", "Recurring item changed"),
    ("recurring.deleted", "Recurring item deleted"),
    ("recurring.confirmed", "Suggestions confirmed"),
    ("recurring.dismissed", "Suggestions dismissed"),
    ("recurring.undone", "Suggestion decision undone"),
    ("tool.called", "Tool used"),
];

/// The codes whose count is of recurring suggestions, which the row's second line says.
const SUGGESTION_CODES: [&str; 3] = [
    "recurring.confirmed",
    "recurring.dismissed",
    "recurring.undone",
];

/// What was done, as the row's first line says it after who did it. A code the page does
/// not know is shown as it is.
pub(crate) fn action_words(code: &str) -> String {
    let words = match code {
        "proposal.created" => "proposed a change",
        "proposal.applied" => "approved a proposal",
        "proposal.rejected" => "rejected a proposal",
        "proposal.failed" => "approved a proposal that could not be applied",
        "recurring.added" => "added a recurring item",
        "recurring.changed" => "changed a recurring item",
        "recurring.deleted" => "deleted a recurring item",
        "recurring.confirmed" => "confirmed recurring suggestions",
        "recurring.dismissed" => "dismissed recurring suggestions",
        "recurring.undone" => "undid a decision on recurring suggestions",
        "tool.called" => "used a tool",
        other => other,
    };
    words.to_owned()
}

/// Where it came from, as the proposals and recurring items name their origins.
pub(crate) fn actor_words(actor: &str) -> &str {
    match actor {
        "person" => "In the app",
        "api_key" => "API key",
        "assistant" => "Assistant",
        "mcp" => "Connected tool",
        "mail" => "Mail",
        "reference" => "Reference list",
        "server" => "Server",
        other => other,
    }
}

/// The row's first line: who, then what.
pub(crate) fn headline(entry: &Activity) -> String {
    let who = match (&entry.user, entry.actor.as_str()) {
        (Some(user), _) => user.clone(),
        (None, "server") => "The server".to_owned(),
        (None, _) => "Someone".to_owned(),
    };
    format!("{who} {}", action_words(&entry.action))
}

/// A snake_case code as the start of a sentence: `set_category` is "Set category".
fn sentence(code: &str) -> String {
    let spaced = code.replace('_', " ");
    let mut letters = spaced.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// The kind and the count an entry keeps, as "Set category, 3 rows".
pub(crate) fn detail_words(detail: Option<&Value>) -> Option<String> {
    let detail = detail?;
    let kind = detail["kind"].as_str().map(sentence);
    let rows = detail["affected"].as_u64().map(|count| match count {
        1 => "1 row".to_owned(),
        count => format!("{count} rows"),
    });
    let words: Vec<String> = [kind, rows].into_iter().flatten().collect();
    (!words.is_empty()).then(|| words.join(", "))
}

/// The person filter's choices: everyone, then each member by name.
pub(crate) fn people_choices(members: &[Member]) -> Vec<(String, String)> {
    let mut choices = vec![(String::new(), "Everyone".to_owned())];
    choices.extend(
        members
            .iter()
            .map(|member| (member.user_id.clone(), member.display_name.clone())),
    );
    choices
}

/// The filter a pick of the two selects makes: a blank value narrows nothing.
pub(crate) fn narrowed(action: &str, user_id: &str) -> ActivityFilter {
    let some = |value: &str| Some(value.to_owned()).filter(|value| !value.is_empty());
    ActivityFilter {
        action: some(action),
        user_id: some(user_id),
    }
}

/// `40 entries` when all are shown, `The newest 50` when the log goes on.
pub(crate) fn count_line(shown: usize, has_more: bool) -> String {
    match (shown, has_more) {
        (_, true) => format!("The newest {shown}"),
        (1, false) => "1 entry".to_owned(),
        _ => format!("{shown} entries"),
    }
}

/// How many recurring suggestions a decision took, as "2 suggestions". A recurring item's own
/// entry counts the one item, which its first line already says.
fn suggestion_words(entry: &Activity) -> Option<String> {
    if !SUGGESTION_CODES.contains(&entry.action.as_str()) {
        return None;
    }
    let count = entry.detail.as_ref()?["count"].as_u64()?;
    Some(match count {
        1 => "1 suggestion".to_owned(),
        count => format!("{count} suggestions"),
    })
}

/// The tool a call used and, unless it answered, how it ended: "Propose set category, refused".
fn tool_words(entry: &Activity) -> Option<String> {
    if entry.action != "tool.called" {
        return None;
    }
    let detail = entry.detail.as_ref()?;
    let tool = sentence(detail["tool"].as_str()?);
    Some(match detail["outcome"].as_str() {
        Some(outcome @ ("refused" | "failed")) => format!("{tool}, {outcome}"),
        _ => tool,
    })
}

/// The row's second line: where it came from, then what kind of change and how many rows or
/// suggestions, or which tool was called.
pub(crate) fn meta_line(entry: &Activity) -> String {
    let from = actor_words(&entry.actor).to_owned();
    let detail = detail_words(entry.detail.as_ref())
        .or_else(|| suggestion_words(entry))
        .or_else(|| tool_words(entry));
    match detail {
        Some(detail) => format!("{from} · {detail}"),
        None => from,
    }
}
