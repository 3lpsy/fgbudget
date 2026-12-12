//! Opposing decisions share a budget lease so only the first can decide a suggestion.

use std::pin::Pin;
use std::task::{Context, Waker};
use std::time::Duration;

use crate::support::TestApp;
use crate::support::api::HOME;
use crate::support::recurring::{
    DECIDE, UNDO, decide, items, linked, scan, series, started, suggestions,
};
use axum::http::Method;
use fgbudget_file_store::FileId;
use fgbudget_queries::{find_file, open_recurring_suggestions, sync_log};
use serde_json::{Value, json};
use tokio::task::unconstrained;

/// Drives `request` until it waits for the budget's lease as number `place` in line, the
/// holder counted, so the order requests take the lease in is known. It must not finish first.
async fn line_up(app: &TestApp, request: Pin<&mut impl Future<Output = Value>>, place: usize) {
    let file_id = FileId::parse(HOME).unwrap();
    let queued = async {
        while app.state.budgets.queued(&file_id) < place {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let lined_up = async {
        tokio::select! {
            answer = request => panic!("a decision finished while the lease was held: {answer}"),
            () = queued => {}
        }
    };
    let bound = tokio::time::timeout(Duration::from_secs(30), lined_up).await;
    bound.expect("a decision never queued for the budget lease");
}

#[tokio::test]
async fn recurring_confirm_and_dismiss_serialize_in_either_order() {
    for actions in [["confirm", "dismiss"], ["dismiss", "confirm"]] {
        let (app, token, checking) = started().await;
        let charges = series(&app, &token, (&checking, "Invented Streaming"), -1299, 4).await;
        scan(&app, &token).await;
        let waiting = suggestions(&app, &token).await;
        assert_eq!(waiting.len(), 1);
        let id = waiting[0]["id"].as_str().unwrap();

        let file_id = FileId::parse(HOME).unwrap();
        let lease = app.state.budgets.lock(&file_id).await;
        // Unconstrained, so tokio's task budget never parks one between its count and its place.
        let request = |action: &str| {
            let data = Some(decide(&[id], action));
            unconstrained(app.api_ok(Method::POST, DECIDE, &token, data))
        };
        let (first, second) = (request(actions[0]), request(actions[1]));
        tokio::pin!(first, second);

        // The lease is first in line; each decision queues behind it in turn.
        line_up(&app, first.as_mut(), 2).await;
        line_up(&app, second.as_mut(), 3).await;
        let open = open_recurring_suggestions(&app.db, HOME, &[id.to_owned()])
            .await
            .unwrap();
        assert_eq!(
            open.len(),
            1,
            "waiting decisions must leave the suggestion open"
        );
        drop(lease);

        let (first, second) = tokio::join!(first, second);
        assert_eq!(first["done"], 1, "{actions:?}: {first}");
        assert_eq!(first["skipped"], json!([]));
        assert_eq!(second["done"], 0, "{actions:?}: {second}");
        assert_eq!(second["skipped"], json!([id]));
        assert!(second["undo"].is_null());
        assert!(suggestions(&app, &token).await.is_empty());

        let listed = items(&app, &token).await;
        let expected = if actions[0] == "confirm" {
            assert_eq!(listed.len(), 1);
            assert_eq!(first["undo"]["item_ids"], json!([listed[0]["id"]]));
            listed[0]["id"].clone()
        } else {
            assert!(listed.is_empty());
            assert_eq!(first["undo"]["item_ids"], json!([]));
            Value::Null
        };
        for charge in charges {
            assert_eq!(linked(&app, &token, &charge).await, expected);
        }
    }
}

/// Steps `work` one await at a time and drops it once `seen` holds, as a request that the
/// deadline or a hang-up drops between two awaits.
async fn cut_off<T>(work: impl Future<Output = T>, mut seen: impl AsyncFnMut() -> bool) {
    let mut work = Box::pin(work);
    let mut cx = Context::from_waker(Waker::noop());
    while !seen().await {
        if work.as_mut().poll(&mut cx).is_ready() {
            return;
        }
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn recurring_confirm_and_undo_cut_off_once_logged_have_moved_their_suggestions() {
    let (app, token, checking) = started().await;
    series(&app, &token, (&checking, "Invented Streaming"), -1299, 4).await;
    scan(&app, &token).await;
    let waiting = suggestions(&app, &token).await;
    let id = waiting[0]["id"].as_str().unwrap().to_owned();
    let file = find_file(&app.db, HOME).await.unwrap().unwrap();
    let group = file.group_id.unwrap();
    let logged = async || sync_log(&app.db, &group).await.unwrap().len();

    let before = logged().await;
    let confirm = app.api_ok(
        Method::POST,
        DECIDE,
        &token,
        Some(decide(&[&id], "confirm")),
    );
    cut_off(confirm, async || logged().await > before).await;
    // A suggestion still open beside its schedule would be confirmed into a second one.
    assert!(suggestions(&app, &token).await.is_empty());
    let made = items(&app, &token).await;
    assert_eq!(made.len(), 1);

    let undo = json!({"suggestion_ids": [id], "item_ids": [made[0]["id"]], "action": "confirm"});
    let before = logged().await;
    cut_off(
        app.api_ok(Method::POST, UNDO, &token, Some(undo)),
        async || logged().await > before,
    )
    .await;
    assert_eq!(suggestions(&app, &token).await.len(), 1);
    assert!(items(&app, &token).await.is_empty());
}
