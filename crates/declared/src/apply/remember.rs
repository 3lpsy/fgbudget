use fgbudget_notices::{Notice, Source, codes, messages, report, resolve};
use fgbudget_orm::DbConnection;
use fgbudget_orm::declared_row::Model;
use fgbudget_queries::{
    declared_notice_told, delete_declared_row, save_declared_row, set_declared_notice_told,
};
use serde_json::json;

use crate::planner::Outcome;
use crate::{DeclaredError, Held, Reason};

/// Stores what a finished run learned: each declared key's record as the run left it, and
/// none for a key that left the declaration, whose row a person keeps or the key takes again
/// by name.
pub(super) async fn remember(
    db: &DbConnection,
    stored: &[Model],
    outcome: &Outcome,
) -> Result<(), DeclaredError> {
    let is_same = |one: &Model, other: &Model| one.kind == other.kind && one.key == other.key;
    for record in &outcome.records {
        if !stored.contains(record) {
            save_declared_row(db, record.clone()).await?;
        }
    }
    for gone in stored {
        if !outcome.records.iter().any(|record| is_same(record, gone)) {
            delete_declared_row(db, &gone.file_id, gone.kind, &gone.key).await?;
        }
    }
    Ok(())
}

/// One line per held row, in an order that does not depend on the declaration's.
fn told(held: &[Held]) -> String {
    let mut lines: Vec<String> = held
        .iter()
        .map(|row| format!("{} {} {}", row.kind.as_str(), row.key, row.reason.as_str()))
        .collect();
    lines.sort();
    lines.join("\n")
}

fn listed(held: &[Held], reason: Reason) -> Vec<String> {
    let of_reason = held.iter().filter(|row| row.reason == reason);
    of_reason
        .map(|row| format!("{} {}", row.kind.as_str(), row.key))
        .collect()
}

/// What the people of a budget read about the declared rows a run left alone. Keys only:
/// no name a person gave a row, and no amount.
fn notice(budget: &str, file_id: &str, held: &[Held]) -> Notice {
    let message = messages::declared_rows_held(held.len());
    // The operator's way back for a deleted row, beside the keys it takes.
    let restore = format!("fgbudget-server declared restore --budget {budget} --row <key>");
    let detail = json!({
        "budget": budget,
        "restore_command": restore,
        "removed": listed(held, Reason::Removed),
        "group_missing": listed(held, Reason::GroupMissing),
        "name_taken": listed(held, Reason::NameTaken),
    });
    // A person's own delete is news, not a fault; a row that waits wants a look.
    let is_waiting = held.iter().any(|row| row.reason != Reason::Removed);
    let code = codes::DECLARED_ROWS_HELD;
    let notice = if is_waiting {
        Notice::warning(Source::Declared, code, message)
    } else {
        Notice::info(Source::Declared, code, message)
    };
    notice.for_budget(file_id).with_detail(detail)
}

/// Files the standing notice of the rows a run did not apply when they are other rows than
/// people were last told of, and takes it out of the feed once there are none. A notice a
/// person dismissed is not filed again for the same rows.
pub(super) async fn tell(
    db: &DbConnection,
    budget: &str,
    file_id: &str,
    held: &[Held],
) -> Result<(), DeclaredError> {
    let now = told(held);
    if now == declared_notice_told(db, file_id).await? {
        return Ok(());
    }
    if held.is_empty() {
        resolve(
            db,
            Source::Declared,
            codes::DECLARED_ROWS_HELD,
            Some(file_id),
        )
        .await;
    } else {
        report(db, notice(budget, file_id, held)).await;
    }
    Ok(set_declared_notice_told(db, file_id, &now).await?)
}
