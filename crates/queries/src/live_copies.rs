use fgbudget_orm::live_copy;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    sea_query::Expr,
};

use crate::QueryError;
use crate::validate::{ensure, is_id};

const NODE_ID_HEX: usize = 16;

/// The live-copy row of a file, made with `node_id` when the file has none yet. An existing
/// row keeps its node: the server is one peer of a budget for good.
pub async fn ensure_live_copy<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    node_id: &str,
) -> Result<live_copy::Model, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    let is_node = node_id.len() == NODE_ID_HEX && node_id.bytes().all(|b| b.is_ascii_hexdigit());
    ensure(is_node, "node id must be 16 hex digits")?;
    if let Some(found) = live_copy::Entity::find_by_id(file_id).one(db).await? {
        return Ok(found);
    }
    let row = live_copy::ActiveModel {
        file_id: Set(file_id.to_owned()),
        node_id: Set(node_id.to_owned()),
        is_blob_current: Set(false),
        log_gap: Set(None),
    };
    Ok(row.insert(db).await?)
}

/// Records whether the stored blob holds everything the live copy does.
pub async fn set_blob_current<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    is_current: bool,
) -> Result<(), QueryError> {
    live_copy::Entity::update_many()
        .col_expr(live_copy::Column::IsBlobCurrent, Expr::value(is_current))
        .filter(live_copy::Column::FileId.eq(file_id))
        .exec(db)
        .await?;
    Ok(())
}

/// Records what the copy's trie root and the group log's differ by now that the copy holds
/// the whole log.
pub async fn set_live_copy_log_gap<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    log_gap: i32,
) -> Result<(), QueryError> {
    live_copy::Entity::update_many()
        .col_expr(live_copy::Column::LogGap, Expr::value(log_gap))
        .filter(live_copy::Column::FileId.eq(file_id))
        .exec(db)
        .await?;
    Ok(())
}
