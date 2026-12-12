use std::collections::HashMap;

use fgbudget_actual_queries::{Payee, accounts, category_groups, payee_names};
use fgbudget_orm::DbConnection;
use fgbudget_wire_meta::ApiError;

use crate::errors::read_error;

pub struct AccountName {
    pub name: String,
    pub offbudget: bool,
    pub closed: bool,
}

/// The live accounts, payees and categories of a budget by id: what turns the ids of a
/// transaction or a rule into names, read once per request.
pub struct Lookup {
    pub accounts: HashMap<String, AccountName>,
    pub payees: HashMap<String, Payee>,
    /// Category id to name.
    pub categories: HashMap<String, String>,
}

/// The names of a budget's live categories by id, for a list that names nothing else.
pub async fn category_names(live: &DbConnection) -> Result<HashMap<String, String>, ApiError> {
    let groups = category_groups(live).await.map_err(read_error)?;
    let categories = groups.into_iter().flat_map(|group| group.categories);
    Ok(categories
        .map(|category| (category.id, category.name))
        .collect())
}

impl Lookup {
    pub async fn load(live: &DbConnection) -> Result<Self, ApiError> {
        let mut found = Self {
            accounts: HashMap::new(),
            payees: HashMap::new(),
            categories: HashMap::new(),
        };
        for account in accounts(live).await.map_err(read_error)? {
            let name = AccountName {
                name: account.name,
                offbudget: account.offbudget,
                closed: account.closed,
            };
            found.accounts.insert(account.id, name);
        }
        for payee in payee_names(live).await.map_err(read_error)? {
            found.payees.insert(payee.id.clone(), payee);
        }
        for group in category_groups(live).await.map_err(read_error)? {
            for category in group.categories {
                found.categories.insert(category.id, category.name);
            }
        }
        Ok(found)
    }

    pub fn account_name(&self, id: &str) -> Option<String> {
        self.accounts.get(id).map(|account| account.name.clone())
    }

    pub fn category_name(&self, id: &str) -> Option<String> {
        self.categories.get(id).cloned()
    }

    /// Whether the account keeps its money outside the budget; an unknown one does not.
    pub fn is_offbudget(&self, id: &str) -> bool {
        self.accounts
            .get(id)
            .is_some_and(|account| account.offbudget)
    }

    /// The payee that stands for an account: paying it is a transfer there.
    pub fn transfer_payee(&self, account: &str) -> Option<&Payee> {
        let mut payees = self.payees.values();
        payees.find(|payee| payee.transfer_account.as_deref() == Some(account))
    }

    /// The payee a person means by a typed name, case aside. Never a transfer payee.
    pub fn payee_named(&self, name: &str) -> Option<&Payee> {
        let wanted = name.trim().to_lowercase();
        let mut named: Vec<&Payee> = self.payees.values().collect();
        // The map has no order; the oldest id keeps the answer the same between requests.
        named.sort_by(|a, b| a.id.cmp(&b.id));
        named.into_iter().find(|payee| {
            payee.transfer_account.is_none() && payee.name.trim().to_lowercase() == wanted
        })
    }
}
