use serde::{Deserialize, Serialize};

use super::Id;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub id: Id,
    pub group_id: Id,
    pub name: String,
    pub hidden: bool,
}

/// A group and its categories in display order, for pickers and the category editor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryGroup {
    pub id: Id,
    pub name: String,
    pub is_income: bool,
    pub hidden: bool,
    pub categories: Vec<Category>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupInput {
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryInput {
    pub group_id: Id,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
}

/// The categories a person may choose from, as `(group name, id, name)` in the budget's
/// order: hidden groups and categories left out. `is_income` narrows to income or to
/// expense categories; `None` offers both.
pub fn category_choices(
    groups: &[CategoryGroup],
    is_income: Option<bool>,
) -> Vec<(String, Id, String)> {
    groups
        .iter()
        .filter(|group| !group.hidden && is_income.is_none_or(|wanted| group.is_income == wanted))
        .flat_map(|group| {
            let shown = group.categories.iter().filter(|category| !category.hidden);
            shown.map(|category| {
                (
                    group.name.clone(),
                    category.id.clone(),
                    category.name.clone(),
                )
            })
        })
        .collect()
}
