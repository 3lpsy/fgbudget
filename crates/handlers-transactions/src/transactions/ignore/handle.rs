use fgbudget_handlers::errors::{change_error, read_error};
use fgbudget_handlers::lookup::Lookup;

use super::group::{CHANGED, members};
use crate::{transactions::data::transaction_data, transactions::data::whole};
use chrono::Utc;
use fgbudget_actual_queries::{
    are_transactions_live, by_imported_id, has_external_transaction_links, transaction_versions,
};
use fgbudget_changes::stored_transaction;
use fgbudget_extractors::OpenBudget;
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::{IgnoreRecord, IgnoreSummary, ignored_transaction};
use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;
use fgbudget_wire_meta::{ApiError, ResponseData};
use std::collections::BTreeMap;

pub(super) fn group_id(file: &file::Model) -> Result<&str, ApiError> {
    file.group_id
        .as_deref()
        .ok_or_else(|| ApiError::conflict("The budget needs a fresh upload."))
}

pub async fn ignore(
    db: &DbConnection,
    budget: &mut OpenBudget<'_>,
    id: &str,
) -> Result<ResponseData<()>, ApiError> {
    let file_id = budget.file().id.clone();
    let group = group_id(budget.file())?.to_owned();
    let previous = ignored_transaction(db, &file_id, &group, id).await?;
    let live = budget.db().await?;
    if let Some(previous) = previous {
        let versions: BTreeMap<String, String> =
            serde_json::from_str(&previous.members).map_err(|_| ApiError::conflict(CHANGED))?;
        let ids = versions.keys().map(String::as_str).collect::<Vec<_>>();
        if transaction_versions(live, &ids).await.map_err(read_error)? == versions {
            return Ok(ResponseData::from_data(()));
        }
        if !are_transactions_live(live, &ids)
            .await
            .map_err(read_error)?
        {
            return Err(ApiError::conflict(CHANGED));
        }
        fgbudget_queries::remove_ignore_record(
            db,
            &previous.file_id,
            &previous.group_id,
            previous.id,
        )
        .await?;
    }
    let row = whole(live, id).await?;
    let ids = members(live, &row).await?;
    let keys = ids.iter().map(String::as_str).collect::<Vec<_>>();
    if fgbudget_queries::has_ignored_members(db, &file_id, &group, &keys).await? {
        return Err(ApiError::conflict(
            "This transaction belongs to an existing ignored group. Restore that group first.",
        ));
    }
    if has_external_transaction_links(live, &keys)
        .await
        .map_err(read_error)?
    {
        return Err(ApiError::conflict(
            "Other live rows depend on this group. Separate their transfer or split first.",
        ));
    }
    let shown = transaction_data(row, &Lookup::load(live).await?);
    let data = IgnoreSummary {
        root_id: shown.id,
        date: shown.date,
        account_name: shown.account_name,
        payee_name: shown.payee_name,
        amount: shown.amount,
        at: Utc::now(),
    };
    let changes = ids
        .into_iter()
        .map(|id| Change::Tombstone {
            table: "transactions".into(),
            id,
        })
        .collect::<Vec<_>>();
    budget
        .emit_ignore(&changes, IgnoreRecord::Add(data))
        .await?;
    Ok(ResponseData::from_data(()))
}

pub async fn restore(
    db: &DbConnection,
    budget: &mut OpenBudget<'_>,
    id: &str,
) -> Result<ResponseData<()>, ApiError> {
    let file = budget.file();
    let Some(record) = ignored_transaction(db, &file.id, group_id(file)?, id).await? else {
        whole(budget.db().await?, id).await?;
        return Ok(ResponseData::from_data(()));
    };
    let expected: BTreeMap<String, String> =
        serde_json::from_str(&record.members).map_err(|_| ApiError::conflict(CHANGED))?;
    let ids = expected.keys().map(String::as_str).collect::<Vec<_>>();
    if !expected.contains_key(id) || ids.len() != record.member_count as usize {
        return Err(ApiError::conflict(CHANGED));
    }
    let live = budget.db().await?;
    if are_transactions_live(live, &ids)
        .await
        .map_err(read_error)?
    {
        fgbudget_queries::remove_ignore_record(db, &record.file_id, &record.group_id, record.id)
            .await?;
        return Ok(ResponseData::from_data(()));
    }
    if transaction_versions(live, &ids).await.map_err(read_error)? != expected
        || has_external_transaction_links(live, &ids)
            .await
            .map_err(read_error)?
    {
        return Err(ApiError::conflict(CHANGED));
    }
    let accounts = fgbudget_actual_queries::accounts(live)
        .await
        .map_err(read_error)?;
    let mut changes = Vec::with_capacity(ids.len());
    for member in ids {
        let row = stored_transaction(live, member)
            .await
            .map_err(change_error)?
            .ok_or_else(|| ApiError::conflict(CHANGED))?;
        if !row.tombstone || row.reconciled {
            return Err(ApiError::conflict(CHANGED));
        }
        if !accounts
            .iter()
            .any(|account| !account.closed && Some(&account.id) == row.account.as_ref())
        {
            return Err(ApiError::conflict(
                "Reopen the original account before restoring this transaction.",
            ));
        }
        if let (Some(account), Some(bank_id)) = (&row.account, &row.imported_id)
            && by_imported_id(live, account, bank_id, false)
                .await
                .map_err(read_error)?
                .is_some()
        {
            return Err(ApiError::conflict(
                "Another live transaction already has this bank identity.",
            ));
        }
        changes.push(Change::Update {
            table: "transactions".into(),
            id: member.to_owned(),
            columns: vec![("tombstone".into(), Value::Number(0.0))],
        });
    }
    budget
        .emit_ignore(&changes, IgnoreRecord::Remove(record.id))
        .await?;
    Ok(ResponseData::from_data(()))
}
