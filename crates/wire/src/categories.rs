use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::validate::{validate_id, validate_name};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryData {
    pub id: String,
    pub group_id: String,
    pub name: String,
    pub hidden: bool,
}

impl ResponsableData for CategoryData {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryGroupData {
    pub id: String,
    pub name: String,
    pub is_income: bool,
    pub hidden: bool,
    pub categories: Vec<CategoryData>,
}

impl ResponsableData for CategoryGroupData {}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupStoreData {
    #[validate(custom(function = "validate_name"))]
    pub name: String,
}

/// What to change of a group or a category; a field left out stays as it is.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameHiddenUpdateData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_name"))]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CategoryStoreData {
    #[validate(custom(function = "validate_id"))]
    pub group_id: String,
    #[validate(custom(function = "validate_name"))]
    pub name: String,
}

/// Where what a deleted category or group held goes; nowhere when left out.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveToQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_id"))]
    pub move_to: Option<String>,
}

/// Where a category goes: into a group, before one of that group's categories or last.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CategoryMoveData {
    #[validate(custom(function = "validate_id"))]
    pub group_id: String,
    #[serde(default)]
    #[validate(custom(function = "validate_id"))]
    pub before_id: Option<String>,
}

/// Where a group goes among the expense groups: before one of them or last.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupMoveData {
    #[serde(default)]
    #[validate(custom(function = "validate_id"))]
    pub before_id: Option<String>,
}
