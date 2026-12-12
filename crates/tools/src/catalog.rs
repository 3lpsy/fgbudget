use fgbudget_handlers::AppState;
use fgbudget_handlers::settings::features::features;
use fgbudget_wire_meta::ApiError;

use crate::Caller;
use crate::propose::PROPOSES;
use crate::read::READS;
use crate::tool::{Class, Need, Tool};
use crate::write::WRITES;
use fgbudget_proposals::Origin;

/// Every tool, reads first, in the order every transport lists them.
pub fn catalog() -> impl Iterator<Item = &'static Tool> {
    READS
        .iter()
        .chain(crate::read::DETAILS)
        .chain(PROPOSES.iter())
        .chain(crate::changes::PROPOSALS)
        .chain(WRITES.iter())
        .chain(crate::changes::WRITES)
}

/// The tool of this name.
pub fn find(name: &str) -> Option<&'static Tool> {
    catalog().find(|tool| tool.name == name)
}

/// The tools this caller is authorized to use with the current server settings.
pub fn offered(state: &AppState, caller: &Caller) -> Vec<&'static Tool> {
    catalog()
        .filter(|tool| ensure_usable(state, caller, tool).is_ok())
        .collect()
}

/// Shared by discovery and execution, including calls made by name.
pub(crate) fn ensure_usable(
    state: &AppState,
    caller: &Caller,
    tool: &Tool,
) -> Result<(), ApiError> {
    for need in tool.needs {
        if matches!(need, Need::ReferencePdf)
            && !(caller.actor.is_session() || caller.actor.is_mcp_budget_manager())
        {
            return Err(ApiError::unauthorized(
                "PDF import requires a signed-in person or a budget write grant",
            ));
        }
        if matches!(need, Need::Admin) && !caller.actor.is_admin() {
            return Err(ApiError::unauthorized(
                "Only admins may read the budget activity log",
            ));
        }
        if !is_on(state, *need) {
            return Err(ApiError::feature_disabled(off_words(*need)));
        }
    }
    if matches!(tool.job, crate::tool::Job::Change(_)) && !caller.actor.is_mcp_budget_manager() {
        return Err(ApiError::unauthorized(
            "Authorize Read + Write again to manage budget records",
        ));
    }
    if tool.class == Class::Propose && !caller.is_proposer() {
        let message = "This caller may only read: changes cannot be proposed with it";
        return Err(ApiError::unauthorized(message));
    }
    if tool.class == Class::Write && (caller.origin != Origin::Mcp || !caller.actor.is_mcp_writer())
    {
        return Err(ApiError::unauthorized(
            "Direct changes require a Read + Write MCP grant",
        ));
    }
    Ok(())
}

fn is_on(state: &AppState, need: Need) -> bool {
    match need {
        Need::ReferencePdf => fgbudget_handlers_reference::pdf::is_enabled(state),
        Need::Admin => true,
        Need::Categorizer => features(state).categorizer,
        Need::Bank => features(state).bank_sync,
        Need::Reference => features(state).reference,
        Need::Inbox => state.bridge.is_some(),
        Need::Recurring => state.recurring.settings.enabled,
        Need::Proposals => state.proposals.settings().enabled,
        Need::Mail => features(state).mail,
        Need::DirectWrites => state.mcp.settings.allow_writes,
    }
}

fn off_words(need: Need) -> &'static str {
    match need {
        Need::ReferencePdf => "PDF import is off on this server",
        Need::Admin => "Admin access is required",
        Need::Categorizer => "The categorizer is off on this server",
        Need::Bank => "Bank sync is off on this server",
        Need::Reference => "Reference data is off on this server",
        Need::Inbox => "The inbox is switched off on this server",
        Need::Recurring => "Recurring payments are switched off on this server",
        Need::Proposals => "Proposals are switched off on this server",
        Need::Mail => "Received mail is switched off on this server",
        Need::DirectWrites => "Direct MCP changes are switched off on this server",
    }
}
