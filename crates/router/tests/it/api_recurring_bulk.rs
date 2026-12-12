//! Bulk decisions may reference more transactions than one transaction lookup allows.

use crate::support::api::HOME;
use crate::support::recurring::{
    DECIDE, ITEMS, charge, item, monthly_day, scan, series, started, suggestions,
};
use axum::http::Method;
use chrono::Utc;
use fgbudget_orm::recurring_suggestion;
use sea_orm::{ActiveModelTrait, ActiveValue::Set, EntityTrait};
use serde_json::json;

#[tokio::test]
async fn recurring_bulk_confirmation_reads_categories_across_transaction_batches() {
    let (app, token, checking) = started().await;
    let charges = series(&app, &token, (&checking, "Invented Streaming"), -1299, 4).await;
    let group = app
        .api_made("/category-groups", &token, json!({"name": "Invented"}))
        .await;
    let category = app
        .api_made(
            "/categories",
            &token,
            json!({
                "name": "Invented Bills", "group_id": group["id"],
            }),
        )
        .await;
    for (index, id) in charges.iter().enumerate() {
        let mut data = charge(
            &checking,
            "Invented Streaming",
            -1299,
            monthly_day(3 - index as u32),
        );
        data["category_id"] = category["id"].clone();
        app.api_ok(
            Method::PUT,
            &format!("/transactions/{id}"),
            &token,
            Some(data),
        )
        .await;
    }
    scan(&app, &token).await;
    let waiting = suggestions(&app, &token).await;
    let original = recurring_suggestion::Entity::find_by_id(waiting[0]["id"].as_str().unwrap())
        .one(&app.db)
        .await
        .unwrap()
        .unwrap();
    recurring_suggestion::Entity::delete_by_id(original.id.clone())
        .exec(&app.db)
        .await
        .unwrap();
    let mut ids = Vec::new();
    for index in 0..100 {
        let id = format!("00000000-0000-4000-8000-{index:012}");
        let mut payload: serde_json::Value = serde_json::from_str(&original.payload).unwrap();
        // Deleted history is valid. Retain a categorized live charge in every series,
        // including those after the first lookup batch.
        let mut history: Vec<String> = (0..113)
            .map(|charge| format!("deleted-{index}-{charge}"))
            .collect();
        history.push(charges[if index < 88 { 0 } else { 3 }].clone());
        payload["charges"] = json!(history);
        recurring_suggestion::ActiveModel {
            id: Set(id.clone()),
            file_id: Set(HOME.to_owned()),
            fingerprint: Set(format!("invented-{index}")),
            state: Set("open".to_owned()),
            confidence: Set(100),
            payload: Set(payload.to_string()),
            created_at: Set(Utc::now()),
            updated_at: Set(Utc::now()),
        }
        .insert(&app.db)
        .await
        .unwrap();
        ids.push(id);
    }
    let done = app
        .api_ok(
            Method::POST,
            DECIDE,
            &token,
            Some(json!({"ids": ids, "action": "confirm"})),
        )
        .await;
    assert_eq!(done["done"], 100, "{done}");
    assert_eq!(done["suggestions"], 0);
    let made = done["undo"]["item_ids"].as_array().unwrap();
    assert_eq!(made.len(), 100);
    let kept = fgbudget_orm::recurring_item::Entity::find()
        .all(&app.db)
        .await
        .unwrap();
    assert_eq!(kept.len(), 100);
    assert!(
        kept.iter()
            .all(|row| row.category_id.as_deref() == category["id"].as_str())
    );
    for id in [made.first().unwrap(), made.last().unwrap()] {
        let shown = app.api_get(&item(id.as_str().unwrap()), &token).await;
        assert_eq!(shown["item"]["category_id"], category["id"], "{shown}");
    }
    let listed = app.api_get(&format!("{ITEMS}/page?size=100"), &token).await;
    assert_eq!(listed["items"].as_array().unwrap().len(), 100);
}
