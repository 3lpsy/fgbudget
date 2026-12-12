use chrono::Utc;
use fgbudget_activity_log::{Entry, codes, record};
use fgbudget_handlers::AppState;
use fgbudget_handlers_proposals::proposals::post::logged_as;
use serde_json::json;

use crate::{Caller, Outcome, Tool};

/// What one call left behind: its budget, once known, and the proposal it filed.
#[derive(Default)]
pub(crate) struct Trail {
    pub budget_id: Option<String>,
    pub proposal_id: Option<String>,
}

/// One log line for every call, and one activity entry once its budget is known. Neither
/// holds an argument or an answer: ids, the tool, how it ended.
pub(crate) async fn called(
    state: &AppState,
    caller: &Caller,
    tool: &Tool,
    outcome: &Outcome,
    trail: &Trail,
) {
    let reason = match outcome {
        Outcome::Refused { code, .. } => Some(code.as_str()),
        Outcome::Done(_) | Outcome::Failed => None,
    };
    tracing::info!(
        tool = tool.name,
        tool_class = tool.class.as_str(),
        budget_id = trail.budget_id.as_deref(),
        origin = caller.origin.as_str(),
        outcome = outcome.as_str(),
        reason,
        "tool called"
    );
    let Some(budget_id) = trail.budget_id.as_deref() else {
        return;
    };
    let detail = json!({
        "tool": tool.name,
        "class": tool.class.as_str(),
        "outcome": outcome.as_str(),
        "reason": reason,
        "origin_ref": caller.origin_ref,
        "proposal_id": trail.proposal_id,
    });
    let entry = Entry::new(
        budget_id,
        logged_as(caller.origin),
        codes::TOOL_CALLED,
        tool.name,
    );
    let entry = entry.by(Some(&caller.actor.user_id)).with_detail(detail);
    record(&state.db, entry, Utc::now()).await;
}
