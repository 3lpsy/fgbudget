use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::{Map, Value};

use crate::error::{RuleError, RuleErrorKind};

/// One row of the budget file's `rules` table.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleRow {
    pub id: String,
    pub stage: Option<String>,
    pub conditions_op: Option<String>,
    pub conditions: Option<String>,
    pub actions: Option<String>,
    pub tombstone: bool,
}

/// One condition or action. The stored text is kept and written back unchanged, so keys, values
/// and shapes this release does not know survive, in their order.
#[derive(Debug, Clone)]
pub struct Item {
    raw: Box<RawValue>,
    json: Value,
}

impl Item {
    /// A new item. Its keys are written in alphabetical order.
    pub fn new(json: Value) -> Result<Self, serde_json::Error> {
        Ok(Self {
            raw: serde_json::value::to_raw_value(&json)?,
            json,
        })
    }

    pub fn json(&self) -> &Value {
        &self.json
    }

    pub(crate) fn object(&self) -> Result<&Map<String, Value>, RuleError> {
        self.json
            .as_object()
            .ok_or_else(|| RuleError::new(RuleErrorKind::Internal, "Item is not an object"))
    }
}

impl PartialEq for Item {
    fn eq(&self, other: &Self) -> bool {
        self.json == other.json
    }
}

/// A rule with its two JSON columns parsed and nothing interpreted.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RuleSpec {
    pub id: String,
    pub stage: Option<String>,
    pub conditions_op: Option<String>,
    pub conditions: Vec<Item>,
    pub actions: Vec<Item>,
}

impl RuleSpec {
    /// Upstream's `ruleModel.toJS`: an empty or missing column is an empty list.
    pub fn parse(row: &RuleRow) -> Result<Self, RuleError> {
        Ok(Self {
            id: row.id.clone(),
            stage: row.stage.clone(),
            conditions_op: row.conditions_op.clone(),
            conditions: parse_items(row.conditions.as_deref())?,
            actions: parse_items(row.actions.as_deref())?,
        })
    }

    /// The row to store. Compact JSON between items, as `JSON.stringify` writes it.
    pub fn to_row(&self) -> Result<RuleRow, serde_json::Error> {
        let text = |items: &[Item]| {
            serde_json::to_string(&items.iter().map(|item| &item.raw).collect::<Vec<_>>())
        };
        Ok(RuleRow {
            id: self.id.clone(),
            stage: self.stage.clone(),
            conditions_op: self.conditions_op.clone(),
            conditions: Some(text(&self.conditions)?),
            actions: Some(text(&self.actions)?),
            tombstone: false,
        })
    }
}

fn parse_items(text: Option<&str>) -> Result<Vec<Item>, RuleError> {
    let Some(text) = text.filter(|text| !text.is_empty()) else {
        return Ok(Vec::new());
    };
    let bad = |_| RuleError::new(RuleErrorKind::Internal, "Cannot parse rule json");
    let value: Value = serde_json::from_str(text).map_err(bad)?;
    if !value.is_array() {
        return Err(RuleError::new(
            RuleErrorKind::Internal,
            "Rule json must be an array",
        ));
    }
    let raws: Vec<Box<RawValue>> = serde_json::from_str(text).map_err(bad)?;
    raws.into_iter()
        .map(|raw| {
            Ok(Item {
                json: serde_json::from_str(raw.get()).map_err(bad)?,
                raw,
            })
        })
        .collect()
}
