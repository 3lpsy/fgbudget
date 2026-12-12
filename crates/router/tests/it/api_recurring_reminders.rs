//! One-time client reminders must not hide recurring charges at the same payee.

use crate::support::api::HOME;
use crate::support::budget::{NODE_A, envelope, sync_request, timestamp};
use crate::support::proposals::row;
use crate::support::recurring::{items, monthly_day, scan, series, started, suggestions};
use serde_json::json;

#[tokio::test]
async fn a_one_time_reminder_does_not_cover_a_monthly_series() {
    let (app, token, account) = started().await;
    let charges = series(&app, &token, (&account, "Invented Streaming"), -1299, 4).await;
    let charge = row(&app, &token, &charges[0]).await;
    let conditions = json!([
        {"op": "is", "field": "description", "value": charge["payee_id"], "type": "id"},
        {"op": "is", "field": "acct", "value": account, "type": "id"},
        {"op": "is", "field": "amount", "value": -1299, "type": "number"},
        {"op": "is", "field": "date", "value": monthly_day(0).to_string(), "type": "date"}
    ]);
    let schedule = "6b248c0d-cdbf-4f9c-bd32-6de75238253d";
    let rule = "dcb9add4-a093-44fa-89ac-1a5b25e02550";
    let actions = json!([{"op": "link-schedule", "value": schedule, "type": "id"}]);
    let fields = [
        ("rules", rule, "conditions", format!("S:{conditions}")),
        ("rules", rule, "actions", format!("S:{actions}")),
        ("rules", rule, "conditions_op", "S:and".to_owned()),
        ("rules", rule, "tombstone", "N:0".to_owned()),
        ("schedules", schedule, "rule", format!("S:{rule}")),
        ("schedules", schedule, "active", "N:1".to_owned()),
        ("schedules", schedule, "completed", "N:0".to_owned()),
        ("schedules", schedule, "tombstone", "N:0".to_owned()),
    ];
    let messages = fields
        .iter()
        .enumerate()
        .map(|(index, (table, id, column, value))| {
            envelope(&timestamp(index as u8, NODE_A), table, id, column, value)
        })
        .collect();
    let file = fgbudget_queries::find_file(&app.db, HOME)
        .await
        .unwrap()
        .unwrap();
    let request = sync_request(HOME, file.group_id.as_deref().unwrap(), messages);
    app.synced(&token, &request).await;

    assert!(items(&app, &token).await.is_empty());
    assert_eq!(scan(&app, &token).await["new"], 1);
    let found = suggestions(&app, &token).await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["payee_id"], charge["payee_id"]);
    assert_eq!(found[0]["cadence"], "monthly");
}
