use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers_transactions::transactions::{bulk, post};
use fgbudget_wire::{BulkActionData, TransactionBulkData, TransactionStoreData};
use fgbudget_wire_meta::ApiError;
use serde::Deserialize;
use serde_json::{Value as Json, json};
use validator::Validate;

use super::Write;

#[derive(Deserialize)]
struct Entry {
    date: String,
    account_id: String,
    amount: i64,
    payee_name: String,
    category_id: Option<String>,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    cleared: bool,
}

fn invalid() -> ApiError {
    ApiError::invalid("The arguments do not fit the transaction tool")
}

pub(crate) async fn run(
    state: &AppState,
    scope: &BudgetScope,
    job: Write,
    args: Json,
) -> Result<Json, ApiError> {
    let id = args["transaction_id"]
        .as_str()
        .ok_or_else(invalid)?
        .to_owned();
    let action = match job {
        Write::Create => {
            let id = uuid::Uuid::parse_str(&id)
                .map_err(|_| ApiError::invalid("transaction_id must be a UUID"))?;
            let entry: Entry = serde_json::from_value(args).map_err(|_| invalid())?;
            let data = TransactionStoreData {
                date: entry.date,
                account_id: entry.account_id,
                amount: entry.amount,
                payee_name: entry.payee_name,
                category_id: entry.category_id,
                notes: entry.notes,
                cleared: entry.cleared,
                transfer_account_id: None,
                splits: vec![],
            };
            data.validate()?;
            let mut budget = scope.open().await?;
            let stored = post::create_once(&mut budget, data, id).await?;
            let transaction = stored
                .data
                .ok_or_else(|| ApiError::panic("Internal server error"))?;
            return Ok(json!({"transaction_id":transaction.id}));
        }
        Write::SetCategory => BulkActionData::SetCategory {
            category_id: args["category_id"].as_str().map(str::to_owned),
        },
        Write::SetPayee => BulkActionData::SetPayee {
            payee_name: args["payee_name"].as_str().ok_or_else(invalid)?.to_owned(),
        },
        Write::SetCleared => BulkActionData::SetCleared {
            cleared: args["cleared"].as_bool().ok_or_else(invalid)?,
        },
    };
    let data = TransactionBulkData {
        ids: vec![id.clone()],
        filter: None,
        action,
    };
    data.validate()?;
    let mut budget = scope.open().await?;
    let result = bulk::handle(state, &mut budget, data)
        .await?
        .data
        .ok_or_else(|| ApiError::panic("Internal server error"))?;
    Ok(json!({"transaction_id":id, "applied":result.applied, "skipped":result.skipped}))
}
