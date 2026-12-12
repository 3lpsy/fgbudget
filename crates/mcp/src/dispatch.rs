use fgbudget_handlers::AppState;
use fgbudget_mcp_wire::codes::{INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND};
use fgbudget_mcp_wire::{
    Answer, Era, Id, Listed, Request, ServerInfo, discover, initialize, tool_done, tool_list,
    tool_refused,
};
use fgbudget_tools::{Caller, Outcome, offered};
use serde_json::{Map, Value as Json};

use crate::instructions::INSTRUCTIONS;

/// Answers one request by its era's methods. A modern request for any other method is 404,
/// a legacy one is the same error at 200, as each transport has it.
pub(crate) async fn dispatch(state: &AppState, caller: &Caller, request: Request) -> Answer {
    let server = ServerInfo {
        name: "fgbudget",
        version: state.server_version,
    };
    let Request {
        id,
        method,
        params,
        era,
    } = request;
    let result = |result: Map<String, Json>| Answer::result(&id, era, server, result);
    match (era, method.as_str()) {
        (Era::Modern, "server/discover") => result(discover(INSTRUCTIONS)),
        (Era::Legacy(_), "initialize") => {
            let asked = params.get("protocolVersion").and_then(Json::as_str);
            result(initialize(asked, server, INSTRUCTIONS))
        }
        (Era::Legacy(_), "ping") => result(Map::new()),
        (_, "tools/list") => result(list(state, caller, era)),
        (_, "tools/call") => call(state, caller, &id, era, server, &params).await,
        (Era::Modern, _) => Answer::error(404, Some(&id), METHOD_NOT_FOUND, "No such method", None),
        (Era::Legacy(_), _) => {
            Answer::error(200, Some(&id), METHOD_NOT_FOUND, "No such method", None)
        }
    }
}

fn list(state: &AppState, caller: &Caller, era: Era) -> Map<String, Json> {
    let tools = offered(state, caller).into_iter().map(|tool| Listed {
        name: tool.name,
        title: tool.title,
        description: tool.description,
        input_schema: tool.input_schema(),
        output_schema: tool.output_schema(),
        is_read_only: tool.is_read_only(),
        is_destructive: tool.is_destructive(),
    });
    tool_list(era, tools.collect())
}

/// A tool's refusal is a result the model reads; only a name the catalog lacks, or the
/// server's own failure, is a protocol error.
async fn call(
    state: &AppState,
    caller: &Caller,
    id: &Id,
    era: Era,
    server: ServerInfo,
    params: &Map<String, Json>,
) -> Answer {
    let Some(name) = params.get("name").and_then(Json::as_str) else {
        return Answer::error(
            200,
            Some(id),
            INVALID_PARAMS,
            "params.name names the tool",
            None,
        );
    };
    let arguments = params.get("arguments").cloned().unwrap_or(Json::Null);
    match fgbudget_tools::call(state, caller, name, arguments).await {
        Err(_) => Answer::error(200, Some(id), INVALID_PARAMS, "No tool has this name", None),
        Ok(Outcome::Done(answer)) => Answer::result(id, era, server, tool_done(answer)),
        Ok(Outcome::Refused { code, message }) => {
            Answer::result(id, era, server, tool_refused(&code, &message))
        }
        Ok(Outcome::Failed) => Answer::error(500, Some(id), INTERNAL_ERROR, "Internal error", None),
    }
}
