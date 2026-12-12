use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Deserializer, Serialize};
use validator::{Validate, ValidationErrors};

use crate::TransactionQuery;
use crate::validate::{invalid, validate_id, validate_ids, validate_typed_payee};

/// The most rows any server takes in one bulk request; `bulk.max_items` is at or below it.
pub const BULK_HARD_MAX: usize = 5000;

// A field that must be sent, and may be sent as null.
fn nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

// A field that is written only when sent: left out is `None`, null is `Some(None)`.
fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/// What a row is put back to by `restore`: only the fields sent are written.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BulkRowData {
    pub id: String,
    #[cfg_attr(feature = "tool-schemas", schemars(with = "Option<Option<String>>"))]
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub category_id: Option<Option<String>>,
    #[cfg_attr(feature = "tool-schemas", schemars(with = "Option<Option<String>>"))]
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub payee_id: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cleared: Option<bool>,
}

/// What a bulk request does to every transaction it names.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum BulkActionData {
    SetCategory {
        #[cfg_attr(feature = "tool-schemas", schemars(with = "Option<String>"))]
        #[serde(deserialize_with = "nullable")]
        category_id: Option<String>,
    },
    /// Empty for no payee.
    SetPayee {
        payee_name: String,
    },
    SetCleared {
        cleared: bool,
    },
    Delete,
    /// The undo of the three setters: `rows` is an earlier answer's `previous`.
    Restore {
        rows: Vec<BulkRowData>,
    },
}

fn check<T>(errors: &mut ValidationErrors, field: &'static str, id: Option<&T>)
where
    T: AsRef<str>,
{
    if let Some(Err(error)) = id.map(|id| validate_id(id.as_ref())) {
        errors.add(field, error);
    }
}

impl Validate for BulkActionData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        match self {
            Self::SetCategory { category_id } => {
                check(&mut errors, "category_id", category_id.as_ref());
            }
            Self::SetPayee { payee_name } => {
                if let Err(error) = validate_typed_payee(payee_name) {
                    errors.add("payee_name", error);
                }
            }
            Self::Restore { rows } => {
                if rows.is_empty() || rows.len() > BULK_HARD_MAX {
                    errors.add("rows", invalid("Restore 1 to 5000 rows at a time"));
                }
                for row in rows {
                    check(&mut errors, "rows", Some(&row.id));
                    check(&mut errors, "rows", row.category_id.iter().flatten().next());
                    check(&mut errors, "rows", row.payee_id.iter().flatten().next());
                }
            }
            Self::SetCleared { .. } | Self::Delete => {}
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// One action for many transactions: the ones `ids` names, or every one `filter` matches.
/// A `restore` names its transactions in its `rows` and takes neither.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransactionBulkData {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<String>,
    /// The list's own query; its paging fields are not read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<TransactionQuery>,
    pub action: BulkActionData,
}

impl Validate for TransactionBulkData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        self.action.validate()?;
        if let Some(filter) = &self.filter {
            filter.validate()?;
        }
        let mut errors = ValidationErrors::new();
        if self.ids.len() > BULK_HARD_MAX {
            errors.add("ids", invalid("Name at most 5000 transactions at a time"));
        }
        if let Err(error) = validate_ids(&self.ids) {
            errors.add("ids", error);
        }
        let named = usize::from(!self.ids.is_empty()) + usize::from(self.filter.is_some());
        let is_restore = matches!(self.action, BulkActionData::Restore { .. });
        if is_restore && named != 0 {
            errors.add("ids", invalid("A restore names its transactions in rows"));
        }
        if !is_restore && named != 1 {
            errors.add("ids", invalid("Send ids or a filter, and not both"));
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// Why a bulk request left one row or item alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BulkSkipReason {
    Transfer,
    Split,
    Part,
    Reconciled,
    ClosedAccount,
    NotFound,
    /// A restore's category or payee no longer exists.
    Stale,
    WrongKind,
    NoSuggestion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkSkipData {
    pub id: String,
    pub reason: BulkSkipReason,
}

/// What an applied row held before a setter changed it: a `restore` row, every field sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkPreviousData {
    pub id: String,
    pub category_id: Option<String>,
    /// Null for a transfer, as on `Transaction`.
    pub payee_id: Option<String>,
    pub cleared: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkPayeeData {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionBulkResultData {
    pub applied: u32,
    pub skipped: Vec<BulkSkipData>,
    /// Empty after a delete and after a restore.
    pub previous: Vec<BulkPreviousData>,
    /// The one payee every row a `set_category` applied to shares.
    pub common_payee: Option<BulkPayeeData>,
}

impl ResponsableData for TransactionBulkResultData {}
