use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_utils::constants::VALIDATION_INVALID_CODE;
use serde_json::Value as Json;

use crate::catalog::{ensure_usable, find};
use crate::read::{self, Read};
use crate::record::{Trail, called};
use crate::schema::check_object;
use crate::tool::Job;
use crate::{Caller, Outcome, Tool, propose};

/// A tool name the catalog does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("No tool has this name")]
pub struct Unknown;

/// Runs one tool for the caller. In order: the arguments are checked against the tool's
/// schema, the budget is authorized as `?budget=` is, the tool's feature and the caller's
/// right to it are checked, and the API's own handler answers. Every call is recorded.
pub async fn call(
    state: &AppState,
    caller: &Caller,
    name: &str,
    arguments: Json,
) -> Result<Outcome, Unknown> {
    let tool = find(name).ok_or(Unknown)?;
    let mut trail = Trail::default();
    let outcome = run(state, caller, tool, arguments, &mut trail).await;
    called(state, caller, tool, &outcome, &trail).await;
    Ok(outcome)
}

async fn run(
    state: &AppState,
    caller: &Caller,
    tool: &Tool,
    arguments: Json,
    trail: &mut Trail,
) -> Outcome {
    // A client may send no arguments at all for a tool that takes none.
    let arguments = match arguments {
        Json::Null => Json::Object(serde_json::Map::new()),
        other => other,
    };
    if let Err(mismatch) = check_object(&arguments, tool.props) {
        return Outcome::refused(VALIDATION_INVALID_CODE, mismatch.0);
    }
    if let Job::Read(Read::Budgets) = tool.job {
        let answer = read::budgets(state, &caller.actor).await;
        return answer.map_or_else(|error| Outcome::from_error(&error), Outcome::answer);
    }
    let named = arguments.get("budget").and_then(Json::as_str);
    let scope = BudgetScope::named(
        state.budgets.clone(),
        state.db.clone(),
        state.scope.clone(),
        &caller.actor,
        named,
    )
    .await;
    let scope = match scope {
        Ok(scope) => scope,
        Err(error) => return Outcome::from_error(&error),
    };
    trail.budget_id = Some(scope.file().id.clone());
    if let Err(error) = ensure_usable(state, caller, tool) {
        return Outcome::from_error(&error);
    }
    match tool.job {
        Job::Change(kind) => {
            let result = match crate::changes::command(kind, arguments) {
                Ok(change) => {
                    fgbudget_handlers_proposals::budget_changes::execute(
                        state,
                        &caller.actor,
                        &scope,
                        change,
                    )
                    .await
                }
                Err(error) => Err(error),
            };
            result.map_or_else(|error| Outcome::from_error(&error), Outcome::changed)
        }
        Job::Read(job) => match read::run(state, &scope, &caller.actor, job, arguments).await {
            Ok(answer) => Outcome::answer(answer),
            Err(error) => Outcome::from_error(&error),
        },
        Job::Write(job) => match crate::write::run(state, &scope, job, arguments).await {
            Ok(answer) => Outcome::answer(answer),
            Err(error) => Outcome::from_error(&error),
        },
        Job::Propose(kind) | Job::ProposeChange(kind) => {
            match propose::run(state, caller, &scope, kind, arguments).await {
                Ok(filed) => {
                    trail.proposal_id = Some(filed.proposal_id);
                    Outcome::changed(filed.answer)
                }
                Err(error) => Outcome::from_error(&error),
            }
        }
    }
}
