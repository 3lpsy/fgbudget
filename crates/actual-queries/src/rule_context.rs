use fgbudget_actual_orm::{account, category, category_mapping, payee, payee_mapping, schedule};
use sea_orm::{ConnectionTrait, EntityTrait};

use crate::QueryError;

/// A payee row as rules read it: deleted rows too, since a rule may still name one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextPayee {
    pub id: String,
    pub name: String,
    pub is_live: bool,
    pub transfer_account: Option<String>,
}

/// What rules and import look up outside a transaction, by raw id as upstream reads the
/// tables (`docs/internal/PROTOCOL.md` sections 12 and 13). Plain rows: the caller builds the
/// rules crate's `World` from them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleContext {
    pub payees: Vec<ContextPayee>,
    /// Category id and its group, every row.
    pub categories: Vec<(String, Option<String>)>,
    /// Ids of the categories that are not deleted.
    pub live_categories: Vec<String>,
    /// Account id and whether it is off budget.
    pub accounts: Vec<(String, bool)>,
    /// Ids of the accounts that are neither deleted nor closed.
    pub open_accounts: Vec<String>,
    /// Schedule id and its rule, deleted schedules included.
    pub schedules: Vec<(String, String)>,
    /// `payee_mapping` and `category_mapping` rows that point somewhere, as `(id, target)`.
    pub mappings: Vec<(String, String)>,
}

pub async fn rule_context<C: ConnectionTrait>(db: &C) -> Result<RuleContext, QueryError> {
    let mut context = RuleContext::default();
    for row in payee::Entity::find().all(db).await? {
        context.payees.push(ContextPayee {
            id: row.id,
            transfer_account: row.transfer_acct,
            name: row.name.unwrap_or_default(),
            is_live: row.tombstone.unwrap_or(0) == 0,
        });
    }
    for row in category::Entity::find().all(db).await? {
        if row.tombstone.unwrap_or(0) == 0 {
            context.live_categories.push(row.id.clone());
        }
        context.categories.push((row.id, row.cat_group));
    }
    for row in account::Entity::find().all(db).await? {
        if row.tombstone.unwrap_or(0) == 0 && row.closed.unwrap_or(0) == 0 {
            context.open_accounts.push(row.id.clone());
        }
        context.accounts.push((row.id, row.offbudget == Some(1)));
    }
    for row in schedule::Entity::find().all(db).await? {
        if let Some(rule) = row.rule {
            context.schedules.push((row.id, rule));
        }
    }
    for row in payee_mapping::Entity::find().all(db).await? {
        if let Some(target) = row.target_id {
            context.mappings.push((row.id, target));
        }
    }
    for row in category_mapping::Entity::find().all(db).await? {
        if let Some(target) = row.transfer_id {
            context.mappings.push((row.id, target));
        }
    }
    Ok(context)
}
