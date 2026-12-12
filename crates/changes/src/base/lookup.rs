use fgbudget_actual_orm::{account, category, category_group, payee, transaction};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use super::{ChangeError, ensure_id};

/// Upstream treats a missing tombstone as live nowhere; neither does this.
fn is_live(tombstone: Option<i64>) -> bool {
    tombstone == Some(0)
}

pub(crate) async fn live_account<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<account::Model, ChangeError> {
    ensure_id(id)?;
    let row = account::Entity::find_by_id(id).one(db).await?;
    row.filter(|row| is_live(row.tombstone))
        .ok_or(ChangeError::NotFound("account"))
}

pub(crate) async fn live_payee<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<payee::Model, ChangeError> {
    ensure_id(id)?;
    let row = payee::Entity::find_by_id(id).one(db).await?;
    row.filter(|row| is_live(row.tombstone))
        .ok_or(ChangeError::NotFound("payee"))
}

pub(crate) async fn live_category<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<category::Model, ChangeError> {
    ensure_id(id)?;
    let row = category::Entity::find_by_id(id).one(db).await?;
    row.filter(|row| is_live(row.tombstone))
        .ok_or(ChangeError::NotFound("category"))
}

pub(crate) async fn live_group<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<category_group::Model, ChangeError> {
    ensure_id(id)?;
    let row = category_group::Entity::find_by_id(id).one(db).await?;
    row.filter(|row| is_live(row.tombstone))
        .ok_or(ChangeError::NotFound("category group"))
}

/// A live transaction; a part only while its parent is live too.
pub(crate) async fn live_transaction<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<transaction::Model, ChangeError> {
    ensure_id(id)?;
    let missing = ChangeError::NotFound("transaction");
    let row = transaction::Entity::find_by_id(id).one(db).await?;
    let row = row.filter(|row| is_live(row.tombstone)).ok_or(missing)?;
    if row.is_child == Some(1) {
        let parent = row.parent_id.as_deref().unwrap_or_default();
        let parent = transaction::Entity::find_by_id(parent).one(db).await?;
        if !parent.is_some_and(|parent| is_live(parent.tombstone)) {
            return Err(ChangeError::NotFound("transaction"));
        }
    }
    Ok(row)
}

/// The live parts of a split, highest `sort_order` first, as the client lists them.
pub(crate) async fn live_parts<C: ConnectionTrait>(
    db: &C,
    parent: &str,
) -> Result<Vec<transaction::Model>, ChangeError> {
    use transaction::Column;
    let mut parts = transaction::Entity::find()
        .filter(Column::ParentId.eq(parent))
        .filter(Column::IsChild.eq(1))
        .filter(Column::Tombstone.eq(0))
        .all(db)
        .await?;
    parts.sort_by(|a, b| {
        let order = |t: &transaction::Model| t.sort_order.unwrap_or_default();
        order(b).total_cmp(&order(a)).then_with(|| a.id.cmp(&b.id))
    });
    Ok(parts)
}

/// The payee that stands for an account in transfers, deleted or not.
pub(crate) async fn transfer_payee<C: ConnectionTrait>(
    db: &C,
    account: &str,
) -> Result<payee::Model, ChangeError> {
    let row = payee::Entity::find()
        .filter(payee::Column::TransferAcct.eq(account))
        .one(db)
        .await?;
    row.ok_or(ChangeError::NotFound("transfer payee"))
}

/// The account a payee stands for, as upstream reads it through `v_payees`: none for an
/// ordinary payee, and none when the account is deleted.
pub(crate) async fn transfer_account<C: ConnectionTrait>(
    db: &C,
    payee: Option<&str>,
) -> Result<Option<String>, ChangeError> {
    let Some(payee) = payee else {
        return Ok(None);
    };
    let row = payee::Entity::find_by_id(payee).one(db).await?;
    let Some(account) = row.and_then(|row| row.transfer_acct) else {
        return Ok(None);
    };
    let live = account::Entity::find_by_id(account.as_str())
        .one(db)
        .await?;
    Ok(live.filter(|row| is_live(row.tombstone)).map(|_| account))
}

pub(crate) async fn is_offbudget<C: ConnectionTrait>(
    db: &C,
    account: &str,
) -> Result<bool, ChangeError> {
    let row = account::Entity::find_by_id(account).one(db).await?;
    Ok(row.is_some_and(|row| row.offbudget == Some(1)))
}
