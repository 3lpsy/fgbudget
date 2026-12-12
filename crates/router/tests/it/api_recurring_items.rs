//! A recurring item made by hand, from a transaction and from a suggestion, edited, paused and
//! deleted through the real router, and what is refused. Every payee and amount is invented.

use crate::support::recurring::{
    ITEMS, NO_ITEM, charge, item, items, linked, monthly_day, scan, series, started, suggestions,
};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;

/// This month's day of a monthly series, `ahead` months on.
fn months_on(ahead: u32) -> String {
    let day = monthly_day(0).checked_add_months(chrono::Months::new(ahead));
    day.unwrap().to_string()
}

#[tokio::test]
async fn recurring_an_item_from_a_transaction_is_edited_paused_and_deleted() {
    let (app, token, checking) = started().await;
    let data = charge(&checking, "Invented Gym", -3900, monthly_day(0));
    let paid = app.api_made("/transactions", &token, data).await;
    let paid = paid["id"].as_str().unwrap().to_owned();

    let new = json!({"transaction_id": paid, "cadence": "monthly"});
    let made = app.api_made(ITEMS, &token, new).await;
    let shown = &made["item"];
    let id = shown["id"].as_str().unwrap().to_owned();
    assert_eq!(made["price_changes"], json!([]));
    assert_eq!(shown["any_date"], false);
    let changed = app
        .api_ok(
            Method::PATCH,
            &item(&id),
            &token,
            Some(json!({"any_date":true})),
        )
        .await;
    assert_eq!(changed["item"]["any_date"], true);
    assert_eq!(changed["item"]["next_due"], shown["next_due"]);
    assert_eq!(shown["name"], "Invented Gym", "its payee's name");
    assert_eq!(
        (shown["amount"].clone(), shown["account_id"].clone()),
        (json!(-3900), json!(checking))
    );
    assert_eq!(
        shown["next_due"],
        json!(months_on(1)),
        "the charge paid its own date"
    );
    assert_eq!(
        (shown["origin"].clone(), shown["charges"].clone()),
        (json!("manual"), json!(1))
    );
    assert_eq!(linked(&app, &token, &paid).await, json!(id));

    let range = json!({"name": "Invented membership", "amount_low": -3500, "amount_high": -4500});
    let edited = app
        .api_ok(Method::PATCH, &item(&id), &token, Some(range))
        .await;
    let edited = &edited["item"];
    assert_eq!(edited["name"], "Invented membership");
    assert_eq!(edited["any_date"], true);
    let ends = (edited["amount_low"].clone(), edited["amount_high"].clone());
    assert_eq!(ends, (json!(-4500), json!(-3500)));
    let paused = json!({"status": "paused", "set_aside": true, "any_date":false});
    let paused = app
        .api_ok(Method::PATCH, &item(&id), &token, Some(paused))
        .await;
    assert_eq!(
        (
            paused["item"]["status"].clone(),
            paused["item"]["set_aside"].clone()
        ),
        (json!("paused"), json!(true))
    );
    assert_eq!(paused["item"]["any_date"], false);
    let summary = app.api_get("/recurring/summary", &token).await;
    assert_eq!(
        (summary["active"].clone(), summary["paused"].clone()),
        (json!(0), json!(1))
    );
    let later = months_on(2);
    let moved = json!({"next_due": later, "status": "active"});
    let moved = app
        .api_ok(Method::PATCH, &item(&id), &token, Some(moved))
        .await;
    assert_eq!(moved["item"]["next_due"], json!(later));

    app.api_ok(Method::DELETE, &item(&id), &token, None).await;
    assert!(items(&app, &token).await.is_empty());
    assert_eq!(
        linked(&app, &token, &paid).await,
        Value::Null,
        "unlinked with its schedule"
    );
    let gone = app
        .api_refused(
            Method::DELETE,
            &item(&id),
            &token,
            None,
            StatusCode::NOT_FOUND,
        )
        .await;
    assert_eq!(gone, "exists");
}

#[tokio::test]
async fn recurring_an_item_from_a_suggestion_takes_the_fields_given() {
    let (app, token, checking) = started().await;
    let rows = series(&app, &token, (&checking, "Invented Water"), -4200, 4).await;
    scan(&app, &token).await;
    let waiting = suggestions(&app, &token).await;
    let suggestion = waiting[0]["id"].as_str().unwrap();

    let new = json!({
        "suggestion_id": suggestion, "name": "Invented water bill", "cadence": "monthly",
        "amount": -4500,
    });
    let made = app.api_made(ITEMS, &token, new).await;
    let shown = &made["item"];
    assert_eq!(
        (shown["name"].clone(), shown["amount"].clone()),
        (json!("Invented water bill"), json!(-4500))
    );
    assert_eq!(
        (shown["origin"].clone(), shown["charges"].clone()),
        (json!("detected"), json!(4))
    );
    for row in &rows {
        assert_eq!(linked(&app, &token, row).await, shown["id"]);
    }
    assert!(
        suggestions(&app, &token).await.is_empty(),
        "the suggestion is confirmed"
    );
    let again = json!({"suggestion_id": suggestion, "cadence": "monthly"});
    let code = app.api_refused(
        Method::POST,
        ITEMS,
        &token,
        Some(again),
        StatusCode::NOT_FOUND,
    );
    assert_eq!(code.await, "exists", "a decided suggestion starts nothing");
}

#[tokio::test]
async fn recurring_a_new_item_or_an_edit_that_says_too_much_or_too_little_is_refused() {
    let (app, token, checking) = started().await;
    let data = charge(&checking, "Invented Gym", -3900, monthly_day(0));
    let paid = app.api_made("/transactions", &token, data).await;
    let paid = paid["id"].as_str().unwrap();

    let refused = [
        json!({"transaction_id": paid, "suggestion_id": NO_ITEM, "cadence": "monthly"}),
        json!({"transaction_id": paid, "cadence": "monthly", "amount": -1, "amount_low": -2, "amount_high": -3}),
        json!({"transaction_id": paid, "cadence": "monthly", "amount_low": -2}),
        json!({"transaction_id": paid, "cadence": "other"}),
        json!({"transaction_id": paid}),
        json!({"transaction_id": paid, "cadence": "monthly", "start": "next week"}),
        json!({"transaction_id": paid, "cadence": "monthly", "name": "a\u{7}bell"}),
        json!({"cadence": "monthly", "amount": -100}),
    ];
    for body in refused {
        let label = body.to_string();
        let reply = app.api(Method::POST, ITEMS, Some(&token), Some(body)).await;
        assert_eq!(reply.status, BAD, "{label}: {}", reply.body);
    }
    let unknown = json!({"transaction_id": NO_ITEM, "cadence": "monthly"});
    let code = app
        .api_refused(
            Method::POST,
            ITEMS,
            &token,
            Some(unknown),
            StatusCode::NOT_FOUND,
        )
        .await;
    assert_eq!(code, "exists");
    let extra = json!({"transaction_id": paid, "cadence": "monthly", "posts": true});
    let reply = app
        .api(Method::POST, ITEMS, Some(&token), Some(extra))
        .await;
    assert_eq!(reply.status, BAD, "an unknown field: {}", reply.body);
    assert!(items(&app, &token).await.is_empty(), "nothing was made");

    let made = app.api_made(
        ITEMS,
        &token,
        json!({"transaction_id": paid, "cadence": "monthly"}),
    );
    let id = made.await["item"]["id"].as_str().unwrap().to_owned();
    for body in [
        json!({"status": "ended"}),
        json!({"cadence": "other"}),
        json!({"next_due": "soon"}),
    ] {
        let label = body.to_string();
        let reply = app
            .api(Method::PATCH, &item(&id), Some(&token), Some(body))
            .await;
        assert_eq!(reply.status, BAD, "{label}: {}", reply.body);
    }
    let code = app
        .api_refused(
            Method::PATCH,
            &item(NO_ITEM),
            &token,
            Some(json!({"name": "x"})),
            StatusCode::NOT_FOUND,
        )
        .await;
    assert_eq!(code, "exists");
}

#[tokio::test]
async fn breakdown_counts_active_schedules_once_and_separates_income() {
    let (app, token, checking) = started().await;
    for (payee, amount, cadence) in [
        ("Annual club", -12_000, "yearly"),
        ("Weekly pass", -1_200, "weekly"),
        ("Monthly stipend", 40_000, "monthly"),
    ] {
        let paid = app
            .api_made(
                "/transactions",
                &token,
                charge(&checking, payee, amount, monthly_day(0)),
            )
            .await;
        app.api_made(
            ITEMS,
            &token,
            json!({"transaction_id":paid["id"],"cadence":cadence}),
        )
        .await;
    }
    let breakdown = app.api_get("/recurring/breakdown", &token).await;
    assert_eq!(
        breakdown["expenses"],
        json!({"weekly":-1431,"monthly":-6200,"yearly":-74400})
    );
    assert_eq!(breakdown["income"]["monthly"], 40_000);
    let summary = app.api_get("/recurring/summary", &token).await;
    assert_eq!(breakdown["net"]["monthly"], 33_800);
    assert_eq!(summary["monthly"], breakdown["net"]["monthly"]);
    assert_eq!(summary["annual"], breakdown["net"]["yearly"]);
    let rows = breakdown["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    let id = rows.iter().find(|r| r["name"] == "Weekly pass").unwrap()["id"]
        .as_str()
        .unwrap();
    app.api_ok(
        Method::PATCH,
        &item(id),
        &token,
        Some(json!({"status":"paused"})),
    )
    .await;
    let updated = app.api_get("/recurring/breakdown", &token).await;
    assert_eq!(updated["rows"].as_array().unwrap().len(), 2);
    assert_eq!(updated["expenses"]["monthly"], -1000);
}
