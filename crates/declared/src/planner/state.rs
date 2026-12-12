use std::collections::HashMap;

use fgbudget_actual_math::Month;
use fgbudget_actual_orm::{message_crdt, zero_budget};
use fgbudget_actual_queries::{Account, Category, CategoryGroup, accounts, category_groups};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder};

use crate::DeclaredError;

/// What a plan is made against: the live rows of a budget and one month's amounts.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct State {
    /// Live accounts, closed ones included.
    pub accounts: Vec<Account>,
    /// Live groups by kind then order, each with its live categories in order.
    pub groups: Vec<CategoryGroup>,
    /// Category id to the month's budgeted amount, for the rows that exist.
    pub amounts: HashMap<String, i64>,
    /// No message was ever logged: the file is as it was created, default rows and all.
    pub is_pristine: bool,
}

impl State {
    pub async fn read<C: ConnectionTrait>(db: &C, month: Month) -> Result<Self, DeclaredError> {
        let rows = zero_budget::Entity::find()
            .filter(zero_budget::Column::Month.eq(i64::from(month.to_yyyymm())))
            .order_by_asc(zero_budget::Column::Id)
            .all(db)
            .await?;
        let mut amounts = HashMap::new();
        for row in rows {
            if let Some(category) = row.category {
                // Clients read the first row of a month and category; ids make that one.
                amounts
                    .entry(category)
                    .or_insert(row.amount.unwrap_or_default());
            }
        }
        Ok(Self {
            accounts: accounts(db).await?,
            groups: category_groups(db).await?,
            amounts,
            is_pristine: message_crdt::Entity::find().count(db).await? == 0,
        })
    }

    pub fn group(&self, id: &str) -> Option<&CategoryGroup> {
        self.groups.iter().find(|group| group.id == id)
    }

    pub fn categories(&self) -> impl Iterator<Item = &Category> {
        self.groups.iter().flat_map(|group| &group.categories)
    }
}
