use fgbudget_hlc::NodeId;
use uuid::Uuid;

/// A new peer id, derived as upstream's `makeClientId`: the last 16 hex digits of a UUID v4.
/// Make one per budget, once, and keep it in the server database.
pub fn generate_node_id() -> NodeId {
    let hex = Uuid::new_v4().simple().to_string();
    // 32 hex digits, so the tail exists and is a valid id; the fallbacks are never taken.
    hex.get(hex.len().saturating_sub(16)..)
        .and_then(|tail| NodeId::new(tail).ok())
        .unwrap_or(NodeId::ZERO)
}
