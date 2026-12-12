use fgbudget_auth::Actor;
use fgbudget_handlers::AppState;
use fgbudget_wire::AssistantData;
use fgbudget_wire_meta::{ApiError, ResponseData};

/// Whether this caller's chat may file proposals: the assistant allows it, proposals are on
/// and the caller is not a read-only key. The tool layer decides the same way.
pub(crate) fn is_proposing_allowed(state: &AppState, actor: &Actor) -> bool {
    let allows = state
        .assistant
        .as_ref()
        .is_some_and(|assistant| assistant.settings().allow_proposals);
    allows && state.proposals.settings().enabled && !actor.is_read_only()
}

/// The assistant this server runs, or the refusal of an act while it is off.
pub(crate) fn enabled(state: &AppState) -> Result<&fgbudget_assistant::Assistant, ApiError> {
    state
        .assistant
        .as_deref()
        .ok_or_else(|| ApiError::feature_disabled("The assistant is not enabled on this server"))
}

/// GET /assistant: on or off, and what this caller may do with it.
pub(crate) fn handle(state: &AppState, actor: &Actor) -> ResponseData<AssistantData> {
    let Some(assistant) = &state.assistant else {
        return ResponseData::from_data(AssistantData::default());
    };
    let settings = assistant.settings();
    ResponseData::from_data(AssistantData {
        enabled: true,
        can_propose: is_proposing_allowed(state, actor),
        model: Some(settings.model_name.clone()),
        max_message_chars: u32::try_from(settings.max_message_chars).unwrap_or(u32::MAX),
        max_turns: settings.max_turns,
    })
}
