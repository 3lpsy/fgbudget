use std::sync::Arc;

use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_inbox::Question;
use fgbudget_orm::file;
use fgbudget_wire::SuggestedData;
use fgbudget_wire_meta::ResponseData;
use fgbudget_worker_api::WorkerControl;

use super::data::{SuggestRefusal, ask_error, asked, only, suggested};

/// Asks the model for the category of one saved transaction and answers its proposal for a
/// form to show. The budget is not written. The proposal is kept on the transaction's open
/// inbox item, unless a read-only key asks: such a key changes nothing stored.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    actor: &Actor,
    file: &file::Model,
    id: &str,
) -> Result<ResponseData<SuggestedData>, SuggestRefusal> {
    ask(bridge, file, id, !actor.is_read_only()).await
}

pub async fn ask(
    bridge: Option<&Arc<dyn WorkerControl>>,
    file: &file::Model,
    id: &str,
    may_store: bool,
) -> Result<ResponseData<SuggestedData>, SuggestRefusal> {
    let inbox = asked(bridge)?;
    let questions = vec![Question::Saved(id.to_owned())];
    let answers = inbox.suggest(&file.id, questions, may_store, Utc::now());
    let proposal = only(answers.await.map_err(ask_error)?)?;
    Ok(ResponseData::from_data(suggested(proposal, None)))
}
