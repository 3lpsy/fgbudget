use fgbudget_mail::mail_by_transaction;
use fgbudget_orm::DbConnection;
use fgbudget_wire::TransactionData;
use fgbudget_wire_meta::ApiError;

use super::data::mail_error;

/// Marks the shown transactions a received message is tied to, in one read.
pub async fn mark_mail(
    db: &DbConnection,
    file_id: &str,
    rows: &mut [TransactionData],
) -> Result<(), ApiError> {
    let ids: Vec<String> = rows.iter().map(|row| row.id.clone()).collect();
    let tied = mail_by_transaction(db, file_id, &ids)
        .await
        .map_err(mail_error)?;
    for row in rows.iter_mut() {
        row.mail_id = tied.get(&row.id).cloned();
    }
    Ok(())
}
