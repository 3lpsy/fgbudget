use fgbudget_changes::{new_id, reconcile_account};
use fgbudget_extractors::OpenBudget;
use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;
use fgbudget_wire::{ReconcileStoreData, ReconciliationData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::count;
use crate::errors::change_error;

const TRANSACTIONS: &str = "transactions";

/// Reconciles an account against a statement: an adjustment for what the cleared balance is
/// off by, then every cleared transaction locked. The answer is read off the change itself.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    account: &str,
    data: ReconcileStoreData,
) -> Result<ResponseData<ReconciliationData>, ApiError> {
    let (now, adjustment_id) = (budget.now(), new_id());
    let live = budget.db().await?;
    let changes =
        reconcile_account(live, now, account, data.statement_balance, &adjustment_id).await;
    let changes = changes.map_err(change_error)?;
    let mut answer = ReconciliationData {
        reconciled_count: 0,
        adjustment: 0,
    };
    let mut locked = 0_i64;
    for change in &changes {
        match change {
            Change::Insert { table, columns, .. } if table == TRANSACTIONS => {
                let amount = columns.iter().find(|(column, _)| column == "amount");
                if let Some((_, Value::Number(amount))) = amount {
                    // Whole minor units, within what an f64 holds exactly.
                    answer.adjustment = *amount as i64;
                }
            }
            // The adjustment is locked with the rest but was not one of them.
            Change::Update { table, id, .. } if table == TRANSACTIONS && *id != adjustment_id => {
                locked += 1;
            }
            _ => {}
        }
    }
    answer.reconciled_count = count(locked);
    budget.emit(&changes).await?;
    Ok(ResponseData::from_data(answer))
}
