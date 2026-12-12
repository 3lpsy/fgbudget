use fgbudget_actual_file::Metadata;
use fgbudget_sync_values::Value;
use serde_json::{Number, Value as Json};

use super::outcome::PrefChange;

const BUDGET_NAME: &str = "budgetName";

/// Keys of `metadata.json` that say which file this is and where its sync stands. A message
/// must not move them; upstream would write any key.
const OWN_KEYS: [&str; 9] = [
    "id",
    "cloudFileId",
    "groupId",
    "lastUploaded",
    "encryptKeyId",
    "lastSyncedTimestamp",
    "resetClock",
    "lastScheduleRun",
    "userId",
];

impl PrefChange {
    /// Writes the change into `metadata`: a string `budgetName`, or any key that is not one of
    /// the file's own. Anything else is left alone.
    pub fn mirror(&self, metadata: &mut Metadata) {
        match (self.key.as_str(), &self.value) {
            (BUDGET_NAME, Value::String(name)) => metadata.budget_name = Some(name.clone()),
            (BUDGET_NAME, _) => {}
            (key, _) if OWN_KEYS.contains(&key) => {}
            (key, value) => {
                metadata.extra.insert(key.to_owned(), json(value));
            }
        }
    }
}

fn json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        // JSON has no NaN or infinity; JavaScript writes them as null too.
        Value::Number(number) => number_json(*number),
        Value::String(text) | Value::Unknown(text) => Json::String(text.clone()),
    }
}

/// A whole number prints without a fraction, as JavaScript writes it.
fn number_json(number: f64) -> Json {
    const EXACT: f64 = 9_007_199_254_740_992.0;
    if number.fract() == 0.0 && number.abs() < EXACT {
        // In range and whole, so the cast is exact.
        return Json::from(number as i64);
    }
    Number::from_f64(number).map_or(Json::Null, Json::Number)
}
