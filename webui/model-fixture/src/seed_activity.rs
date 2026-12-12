//! The activity log a new fixture starts with: what proposals did over the last days, the
//! changes to recurring items since and two calls of a connected tool, by invented people,
//! newest first, more than one step of the page holds.
use serde_json::json;

use crate::seed::clock;
use fgbudget_webui_model::Activity;

/// How many proposal entries the log starts with.
pub(super) const ACTIVITY_ENTRIES: i64 = 64;

/// One entry of each recurring code, newer than the proposals': the code, who, the subject and
/// the count the server keeps, which is of suggestions for a decision and 1 for an item.
const RECURRING: [(&str, (&str, &str), &str, u64); 6] = [
    ("recurring.changed", ("user-sam", "Sam"), "rec-lumen", 1),
    ("recurring.undone", ("user-alex", "Alex"), "suggestions", 1),
    (
        "recurring.dismissed",
        ("user-alex", "Alex"),
        "suggestions",
        1,
    ),
    ("recurring.confirmed", ("user-sam", "Sam"), "suggestions", 2),
    ("recurring.deleted", ("user-sam", "Sam"), "rec-old-gym", 1),
    ("recurring.added", ("user-alex", "Alex"), "rec-lumen", 1),
];

/// The newest entries, a connected tool's calls on Sam's key, newest first: the tool, its class,
/// how the call ended and the refusal's code.
const TOOL_CALLS: [(&str, &str, &str, Option<&str>); 2] = [
    (
        "propose_set_category",
        "propose",
        "refused",
        Some("unauthorized"),
    ),
    ("list_accounts", "read", "done", None),
];

/// Each entry with the id of the user behind it, which the person filter matches.
pub(super) fn recent_activity() -> Vec<(Option<&'static str>, Activity)> {
    let mut entries = tool_activity();
    entries.extend(recurring_activity());
    entries.extend(proposal_activity());
    entries
}

/// The tool calls, ten seconds apart and newer than every other entry.
fn tool_activity() -> Vec<(Option<&'static str>, Activity)> {
    let now = clock().now;
    let older = i64::try_from(RECURRING.len() + TOOL_CALLS.len()).unwrap_or_default();
    TOOL_CALLS
        .into_iter()
        .zip(0_i64..)
        .map(|((tool, class, outcome, reason), index)| {
            let detail = json!({
                "tool": tool, "class": class, "outcome": outcome, "reason": reason,
                "origin_ref": "budget-tools", "proposal_id": null,
            });
            let activity = Activity {
                id: ACTIVITY_ENTRIES + older - index,
                at: now - (index + 1) * 10,
                actor: "mcp".into(),
                user: Some("Sam".to_owned()),
                action: "tool.called".into(),
                subject: tool.into(),
                detail: Some(detail),
            };
            (Some("user-sam"), activity)
        })
        .collect()
}

/// The recurring entries, a minute apart and newer than every proposal's.
fn recurring_activity() -> Vec<(Option<&'static str>, Activity)> {
    let now = clock().now;
    let newest = ACTIVITY_ENTRIES + i64::try_from(RECURRING.len()).unwrap_or_default();
    RECURRING
        .into_iter()
        .zip(0_i64..)
        .map(|((action, (user_id, name), subject, count), index)| {
            let activity = Activity {
                id: newest - index,
                at: now - (index + 1) * 60,
                actor: "person".into(),
                user: Some(name.to_owned()),
                action: action.into(),
                subject: subject.into(),
                detail: Some(json!({ "count": count })),
            };
            (Some(user_id), activity)
        })
        .collect()
}

/// Who proposed, in turn: the actor and the user behind it, by id and by name.
const PROPOSERS: [(&str, Option<(&str, &str)>); 4] = [
    ("api_key", Some(("user-sam", "Sam"))),
    ("assistant", Some(("user-alex", "Alex"))),
    ("mcp", Some(("user-sam", "Sam"))),
    ("mail", Some(("user-alex", "Alex"))),
];
const KINDS: [&str; 3] = ["set_category", "create_category", "rename_category"];

/// The proposal entries: every other one proposes and the next decides it.
fn proposal_activity() -> Vec<(Option<&'static str>, Activity)> {
    let now = clock().now;
    (0..ACTIVITY_ENTRIES)
        .map(|index| {
            let number = ACTIVITY_ENTRIES - index;
            let step = usize::try_from(number).unwrap_or_default();
            let kind = KINDS[step % KINDS.len()];
            // Every other entry proposes; the next decides it, mostly by approving.
            let (actor, user, action, detail) = if number % 2 == 1 {
                let (actor, user) = PROPOSERS[(step / 2) % PROPOSERS.len()];
                let affected = 1 + number % 5;
                let detail = json!({ "kind": kind, "affected": affected });
                (actor, user, "proposal.created", detail)
            } else {
                let decided = match number % 10 {
                    4 => "proposal.rejected",
                    8 => "proposal.failed",
                    _ => "proposal.applied",
                };
                let user = if number % 4 == 0 {
                    ("user-alex", "Alex")
                } else {
                    ("user-sam", "Sam")
                };
                ("person", Some(user), decided, json!({ "kind": kind }))
            };
            let activity = Activity {
                id: number,
                at: now - index * 5_400 - 600,
                actor: actor.into(),
                user: user.map(|(_, name)| name.to_owned()),
                action: action.into(),
                subject: format!("proposal-{}", (number + 1) / 2),
                detail: Some(detail),
            };
            (user.map(|(id, _)| id), activity)
        })
        .collect()
}
