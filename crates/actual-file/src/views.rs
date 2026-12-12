use fgbudget_actual_orm::meta;
use md5::{Digest, Md5};
use sea_orm::{
    ActiveValue::Set, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait,
    sea_query::OnConflict,
};

/// The script a v26.10.0 client derives from its query schema and runs to build the views. The
/// bytes are the client's, whitespace included: its hash is taken over them.
pub const VIEW_SCRIPT: &str = include_str!("../sql/views.sql");

/// The `__meta__` key under which a client keeps the hash of the view script it last ran.
pub const VIEW_HASH_KEY: &str = "view-hash";

/// The md5 of the view script in lowercase hex, as the client stores it.
pub fn view_hash() -> String {
    Md5::digest(VIEW_SCRIPT.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Rebuilds the views when the stored hash is not this script's, as a client does on load.
/// Returns whether it rebuilt them.
pub async fn ensure_views(db: &DatabaseConnection) -> Result<bool, DbErr> {
    let stored = meta::Entity::find_by_id(VIEW_HASH_KEY).one(db).await?;
    let hash = view_hash();
    if stored.and_then(|row| row.value).as_deref() == Some(hash.as_str()) {
        return Ok(false);
    }
    db.execute_unprepared(VIEW_SCRIPT).await?;
    meta::Entity::insert(meta::ActiveModel {
        key: Set(VIEW_HASH_KEY.to_owned()),
        value: Set(Some(hash)),
    })
    .on_conflict(
        OnConflict::column(meta::Column::Key)
            .update_column(meta::Column::Value)
            .to_owned(),
    )
    .exec_without_returning(db)
    .await?;
    Ok(true)
}
