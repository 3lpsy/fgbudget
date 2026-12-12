use std::collections::HashSet;
use std::sync::Arc;

use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_inbox::Question;
use fgbudget_orm::file;
use fgbudget_wire::{SuggestionItemData, SuggestionsData, SuggestionsResultData};
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{SuggestRefusal, ask_error, asked, row_error, suggested};

/// Asks the model about several saved transactions, one after another, and answers one
/// entry per distinct id in the order sent. A row that cannot be asked about, or that the
/// model gave nothing usable for, says why and does not fail the others.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    actor: &Actor,
    file: &file::Model,
    data: SuggestionsData,
) -> Result<ResponseData<SuggestionsResultData>, SuggestRefusal> {
    ask(bridge, file, data, !actor.is_read_only()).await
}

pub async fn ask(
    bridge: Option<&Arc<dyn WorkerControl>>,
    file: &file::Model,
    data: SuggestionsData,
    may_store: bool,
) -> Result<ResponseData<SuggestionsResultData>, SuggestRefusal> {
    let inbox = asked(bridge)?;
    let cap = inbox.settings().suggest_cap();
    let mut seen = HashSet::new();
    let ids = data.ids.into_iter();
    let ids: Vec<String> = ids.filter(|id| seen.insert(id.clone())).collect();
    if ids.len() > cap as usize {
        let message = format!("At most {cap} transactions can be asked about at once");
        return Err(ApiError::invalid(message).into());
    }
    let questions = ids.iter().cloned().map(Question::Saved).collect();
    let answers = inbox.suggest(&file.id, questions, may_store, Utc::now());
    let answers = answers.await.map_err(ask_error)?;
    let items = ids.into_iter().zip(answers).map(|(id, answer)| {
        let (suggestion, error) = match answer {
            Ok(proposal) => (Some(suggested(proposal, None)), None),
            Err(why) => (None, Some(row_error(why))),
        };
        SuggestionItemData {
            id,
            suggestion,
            error,
        }
    });
    Ok(ResponseData::from_data(SuggestionsResultData {
        items: items.collect(),
    }))
}
