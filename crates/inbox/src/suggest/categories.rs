use std::collections::{HashMap, HashSet};

use fgbudget_actual_queries::category_groups;
use fgbudget_categorizer::{Category, CategorySet};
use sea_orm::ConnectionTrait;

use crate::InboxError;

/// The most categories a model is offered, which is the categorizer's own bound.
const MAX_OFFERED: usize = 200;

/// The budget's live categories: every name by id, and the set a model may choose from.
pub(crate) struct Categories {
    pub names: HashMap<String, String>,
    /// The categories not hidden, in the budget's order. None when there is none to offer.
    pub offered: Option<CategorySet>,
    /// Every category a person sees: neither it nor its group is hidden.
    visible: HashSet<String>,
    /// The categories that are income, by their own flag or their group's.
    income: HashSet<String>,
}

impl Categories {
    pub(crate) async fn load<C: ConnectionTrait>(db: &C) -> Result<Self, InboxError> {
        let mut names = HashMap::new();
        let mut offered = Vec::new();
        let (mut visible, mut income) = (HashSet::new(), HashSet::new());
        for group in category_groups(db).await? {
            for category in group.categories {
                names.insert(category.id.clone(), category.name.clone());
                if group.is_income || category.is_income {
                    income.insert(category.id.clone());
                }
                if !group.hidden && !category.hidden {
                    visible.insert(category.id.clone());
                }
                if !group.hidden && !category.hidden && offered.len() < MAX_OFFERED {
                    offered.push(Category {
                        id: category.id,
                        group: group.name.clone(),
                        name: category.name,
                    });
                }
            }
        }
        // An id the categorizer refuses (not a plain token) is left out, not fatal.
        offered.retain(|category| CategorySet::new(vec![category.clone()]).is_ok());
        Ok(Self {
            names,
            offered: CategorySet::new(offered).ok(),
            visible,
            income,
        })
    }

    /// Whether a suggestion may name this category: it is live and a person can see it.
    pub(crate) fn is_suggestable(&self, id: &str) -> bool {
        self.visible.contains(id)
    }

    /// Whether a model may file this amount there. Money leaving an account is not income,
    /// whatever a reply says; a refund into an expense category is common and stays allowed.
    pub(crate) fn is_fit_for(&self, id: &str, amount: i64) -> bool {
        self.is_suggestable(id) && !(amount < 0 && self.income.contains(id))
    }
}
