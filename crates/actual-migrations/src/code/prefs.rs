use sea_orm::{ConnectionTrait, DatabaseConnection, DbErr};
use serde_json::Value;

use super::statement::statement;
use crate::js::string_of;

const TABLE: &str = "
    CREATE TABLE preferences
       (id TEXT PRIMARY KEY,
        value TEXT);
  ";

const SYNCED_KEYS: [&str; 6] = [
    "firstDayOfWeekIdx",
    "dateFormat",
    "numberFormat",
    "hideFraction",
    "isPrivacyEnabled",
    "budgetType",
];

const SYNCED_PREFIXES: [&str; 9] = [
    "show-extra-balances-",
    "hide-cleared-",
    "parse-date-",
    "csv-mappings-",
    "csv-delimiter-",
    "csv-has-header-",
    "ofx-fallback-missing-payee-",
    "flip-amount-",
    "flags.",
];

fn is_synced(key: &str) -> bool {
    SYNCED_KEYS.contains(&key) || SYNCED_PREFIXES.iter().any(|prefix| key.starts_with(prefix))
}

/// 1723665565000: the `preferences` table, seeded with the synced settings that lived in
/// `metadata.json` until then. Metadata that is missing or not an object seeds nothing.
pub(super) async fn run(db: &DatabaseConnection, metadata: Option<&Value>) -> Result<(), DbErr> {
    db.execute_unprepared(TABLE).await?;
    let Some(Value::Object(prefs)) = metadata else {
        return Ok(());
    };
    for (key, value) in prefs.iter().filter(|(key, _)| is_synced(key)) {
        db.execute_raw(statement(
            "INSERT INTO preferences (id, value) VALUES (?, ?)",
            [key.clone().into(), string_of(value).into()],
        ))
        .await?;
    }
    Ok(())
}
