use fgbudget_orm::DbConnection;
use fgbudget_queries::sync_messages_page;
use fgbudget_sync_core::Message;
use fgbudget_sync_proto::MessageEnvelope;

use crate::RegistryError;

/// Messages read and decoded at a time. A whole log of hundreds of thousands, decoded in one
/// go, would hold an async thread for seconds.
const PAGE: usize = 5_000;

/// A sync group's whole log, decoded, in timestamp order.
pub(crate) async fn load_log(
    db: &DbConnection,
    group_id: &str,
) -> Result<Vec<Message>, RegistryError> {
    let mut messages: Vec<Message> = Vec::new();
    let mut since = String::new();
    loop {
        let rows = sync_messages_page(db, group_id, &since, PAGE as u64).await?;
        let next = rows.last().map(|row| row.timestamp.clone());
        let is_last = rows.len() < PAGE;
        for row in rows {
            let envelope = MessageEnvelope {
                timestamp: row.timestamp,
                is_encrypted: row.is_encrypted,
                content: row.content,
            };
            messages.push(Message::from_envelope(&envelope)?);
        }
        match next {
            Some(next) if !is_last => since = next,
            _ => return Ok(messages),
        }
    }
}
