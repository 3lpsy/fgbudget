use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::validate::{validate_ids, validate_payee_name};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayeeData {
    pub id: String,
    pub name: String,
    pub transaction_count: u32,
    /// `YYYY-MM-DD` of its newest transaction.
    pub last_used: Option<String>,
    /// The category a rule always gives the payee.
    pub rule_category_name: Option<String>,
}

impl ResponsableData for PayeeData {}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PayeeStoreData {
    #[validate(custom(function = "validate_payee_name"))]
    pub name: String,
}

/// The payees that become one with the payee the request names.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MergePayeesData {
    #[validate(
        length(min = 1, max = 500, message = "Merge 1 to 500 payees at a time"),
        custom(function = "validate_ids")
    )]
    pub payee_ids: Vec<String>,
}
