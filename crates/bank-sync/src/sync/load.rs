use std::collections::{HashMap, HashSet};

use fgbudget_actual_queries::{
    ImportRow, RuleContext, StoredSchedule, accounts, import_rows, rule_context, rules,
    stored_schedules,
};
use fgbudget_import::Existing;
use fgbudget_rules::RuleRow;
use sea_orm::ConnectionTrait;

use super::holds::{is_held, is_retired};
use crate::BankSyncError;

/// Everything an import into one account reads, as plain rows: read under the lease, planned
/// without it being awaited on.
pub(crate) struct Loaded {
    pub context: RuleContext,
    pub rules: Vec<RuleRow>,
    pub schedules: Vec<StoredSchedule>,
    pub existing: Vec<Existing>,
    pub unlinked_holds: HashSet<String>,
    pub any_date: HashSet<String>,
    pub inactive: HashSet<String>,
    /// The names of the budget's accounts, closed ones included.
    pub account_names: Vec<String>,
}

fn existing(rows: Vec<ImportRow>) -> Vec<Existing> {
    let mut children: HashMap<String, Vec<String>> = HashMap::new();
    for row in &rows {
        if let (true, false, Some(parent)) = (row.is_child, row.tombstone, &row.parent_id) {
            children
                .entry(parent.clone())
                .or_default()
                .push(row.id.clone());
        }
    }
    // A row a merge absorbed stays deleted with the bank's id it brought; the row that kept
    // the id is the one the bank's next report is about.
    let carried: HashSet<String> = rows
        .iter()
        .filter(|row| !row.tombstone)
        .filter_map(|row| row.imported_id.clone())
        .collect();
    let is_shadow = |row: &ImportRow| {
        row.tombstone
            && row
                .imported_id
                .as_ref()
                .is_some_and(|id| carried.contains(id))
    };
    // A starting balance is no purchase: a bank row of its amount must not be matched to it.
    rows.into_iter()
        .filter(|row| !is_shadow(row) && !row.starting_balance)
        .map(|row| Existing {
            is_transfer: row.transfer_id.is_some(),
            children: children.remove(&row.id).unwrap_or_default(),
            id: row.id,
            date: row.date.to_string(),
            amount: row.amount,
            payee: row.payee,
            category: row.category,
            notes: row.notes,
            imported_id: row.imported_id,
            imported_payee: row.imported_payee,
            cleared: row.cleared,
            reconciled: row.reconciled,
            is_parent: row.is_parent,
            is_child: row.is_child,
            tombstone: row.tombstone,
            // A deleted hold counts only when a sync retired it: a booking may still be its.
            held: is_held(row.cleared, row.raw_synced_data.as_deref())
                && (!row.tombstone || is_retired(row.raw_synced_data.as_deref())),
            raw_synced_data: row.raw_synced_data,
        })
        .collect()
}

pub(crate) async fn load<C: ConnectionTrait>(
    db: &C,
    account: &str,
    metadata: &[fgbudget_orm::recurring_item::Model],
) -> Result<Loaded, BankSyncError> {
    let context = rule_context(db).await?;
    if !context.open_accounts.iter().any(|id| id == account) {
        return Err(BankSyncError::NotFound("open budget account"));
    }
    let rules = rules(db)
        .await?
        .into_iter()
        .map(|row| RuleRow {
            id: row.id,
            stage: row.stage,
            conditions_op: row.conditions_op,
            conditions: row.conditions,
            actions: row.actions,
            tombstone: false,
        })
        .collect();
    let rows = import_rows(db, account).await?;
    let unlinked_holds = rows
        .iter()
        .filter(|row| {
            !row.tombstone
                && !row.cleared
                && !row.reconciled
                && !row.is_child
                && !row.is_parent
                && row.transfer_id.is_none()
                && row.schedule.is_none()
                && is_held(row.cleared, row.raw_synced_data.as_deref())
        })
        .map(|row| row.id.clone())
        .collect();
    Ok(Loaded {
        any_date: metadata
            .iter()
            .filter(|row| row.any_date)
            .map(|row| row.schedule_id.clone())
            .collect(),
        inactive: metadata
            .iter()
            .filter(|row| row.status != "active")
            .map(|row| row.schedule_id.clone())
            .collect(),
        unlinked_holds,
        context,
        rules,
        account_names: accounts(db)
            .await?
            .into_iter()
            .map(|account| account.name)
            .collect(),
        schedules: stored_schedules(db).await?,
        existing: existing(rows),
    })
}
