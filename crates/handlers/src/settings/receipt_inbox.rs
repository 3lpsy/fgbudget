use fgbudget_orm::DbConnection;
use fgbudget_queries::receipt_stats;
use fgbudget_wire::ReceiptInboxData;
use fgbudget_wire_meta::{ApiError, ResponseData};

/// Older clients read historical counts here even after their intake has retired.
pub async fn handle(
    db: &DbConnection,
    file_id: &str,
) -> Result<ResponseData<ReceiptInboxData>, ApiError> {
    let stats = receipt_stats(db, file_id).await?;
    Ok(ResponseData::from_data(ReceiptInboxData {
        enabled: false,
        address: None,
        received_count: u32::try_from(stats.received).unwrap_or(u32::MAX),
        waiting_count: u32::try_from(stats.waiting).unwrap_or(u32::MAX),
        last_received_at: stats.last_received_at.map(|at| at.timestamp()),
    }))
}
