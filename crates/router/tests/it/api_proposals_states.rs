//! A proposal's life through the real router: stale and failed approvals, two approvals at
//! once, rejection, expiry, what may not be proposed at all, and the count of what waits.
//! Every payee, category and amount is invented.

use crate::support::TestApp;
use crate::support::api::{HOME, household, keys};
use crate::support::proposals::{
    PROPOSALS, account, approve_path, approved, budget, counts, decide, entry, file, filing, id,
    listed, noted, on, proposed, refused, reject_path, rejected, row, rule, shown, snapshot,
    started, take_back, this_month,
};
use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use fgbudget_file_store::FileId;
use fgbudget_handlers::ProposalSettings;
use fgbudget_orm::proposal;
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;
const CONFLICT: StatusCode = StatusCode::CONFLICT;
const BULK: &str = "/proposals/bulk";

/// A refusal of `POST /proposals`: its code.
async fn unproposable(app: &TestApp, token: &str, data: Value, status: StatusCode) -> String {
    app.api_refused(Method::POST, PROPOSALS, token, Some(data), status)
        .await
}

/// Sets when a stored proposal runs out, as time passing would.
async fn expire_at(app: &TestApp, which: &str, at: chrono::DateTime<Utc>) {
    let changed = proposal::Entity::update_many()
        .col_expr(proposal::Column::ExpiresAt, Expr::value(at))
        .filter(proposal::Column::Id.eq(which))
        .exec(&app.db)
        .await
        .unwrap();
    assert_eq!(changed.rows_affected, 1, "one proposal to expire");
}

#[tokio::test]
async fn proposals_stale_approval_is_refused_and_replaces_the_preview_then_the_next_applies() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let grocer = made.rows[0].as_str();
    let waiting = filing(&app, &token, &[grocer], &made.groceries).await;
    let first = shown(&app, &token, &waiting).await;
    assert_eq!(first["preview"]["rows"][0]["before"], Value::Null);

    // The row gets another category before anyone approves.
    file(&app, &token, grocer, &made.pets).await;
    let code = refused(&app, &token, &approve_path(&waiting), CONFLICT).await;
    assert_eq!(code, "conflict", "a stale approval");
    let now = row(&app, &token, grocer).await;
    assert_eq!(now["category_id"], made.pets.as_str(), "nothing applied");

    let revised = shown(&app, &token, &waiting).await;
    assert_eq!(revised["state"], "pending", "still waits: {revised}");
    assert!(revised["revised_at"].is_i64(), "revised_at of {revised}");
    assert!(revised["decided_at"].is_null() && revised["decided_by"].is_null());
    assert!(revised["reason"].is_null(), "no failure: {revised}");
    assert_eq!(
        revised["preview"]["rows"][0]["before"], "Pets",
        "the preview is of the budget as it is now"
    );
    assert_eq!(revised["preview"]["rows"][0]["after"], "Groceries");
    let one = json!({"enabled": true, "pending": 1});
    assert_eq!(counts(&app, &token).await, one, "still counted");

    // Approved again with the new preview seen, it applies and takes back to Pets.
    let decision = approved(&app, &token, &waiting).await;
    assert_eq!(decision["proposal"]["state"], "applied", "{decision}");
    let now = row(&app, &token, grocer).await;
    assert_eq!(now["category_id"], made.groceries.as_str(), "applied");
    take_back(&app, &token, &decision["proposal"]["undo"]).await;
    let now = row(&app, &token, grocer).await;
    assert_eq!(now["category_id"], made.pets.as_str(), "undone to Pets");
}

#[tokio::test]
async fn proposals_an_approval_of_a_preview_revised_since_it_was_shown_is_stale() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let grocer = made.rows[0].as_str();
    let waiting = filing(&app, &token, &[grocer], &made.groceries).await;
    assert!(shown(&app, &token, &waiting).await["revised_at"].is_null());

    // One view's approval finds the budget moved and replaces the preview.
    file(&app, &token, grocer, &made.pets).await;
    refused(&app, &token, &approve_path(&waiting), CONFLICT).await;
    let revised = shown(&app, &token, &waiting).await;
    let at = revised["revised_at"].as_i64().unwrap();

    // Another view still shows the first preview: it is told to look again, nothing changes.
    let unseen = format!("{}?revised_at=0", approve_path(&waiting));
    let code = refused(&app, &token, &unseen, CONFLICT).await;
    assert_eq!(code, "conflict", "an approval of an unseen preview");
    let still = shown(&app, &token, &waiting).await;
    assert_eq!(still["state"], "pending", "{still}");
    assert_eq!(still["revised_at"], at, "no new revision");
    let now = row(&app, &token, grocer).await;
    assert_eq!(now["category_id"], made.pets.as_str(), "nothing applied");
    let bulk = json!({"ids": [waiting], "action": {"type": "approve"}, "revised_at": {}});
    let done = app.api_ok(Method::POST, BULK, &token, Some(bulk)).await;
    assert_eq!(done["skipped"][0]["reason"], "stale", "{done}");

    // Shown the new preview, the approval applies it.
    let seen = format!("{}?revised_at={at}", approve_path(&waiting));
    let decision = app.api_ok(Method::POST, &seen, &token, None).await;
    assert_eq!(decision["proposal"]["state"], "applied", "{decision}");
    let now = row(&app, &token, grocer).await;
    assert_eq!(now["category_id"], made.groceries.as_str(), "applied");
}

#[tokio::test]
async fn proposals_an_approval_whose_request_is_cut_off_still_settles() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let grocer = made.rows[0].as_str();
    let waiting = filing(&app, &token, &[grocer], &made.groceries).await;
    let id = FileId::parse(HOME).unwrap();

    // Held as a long write holds it: the approval claims the proposal, then waits its turn.
    let held = app.state.budgets.lock(&id).await;
    let path = approve_path(&waiting);
    let mut approval = Box::pin(app.api(Method::POST, &path, Some(&token), None));
    while app.state.budgets.queued(&id) < 2 {
        let tick = std::time::Duration::from_millis(10);
        let early = tokio::time::timeout(tick, approval.as_mut()).await;
        assert!(early.is_err(), "an approval went past the held budget");
    }
    // Dropped where it waits, as the route's deadline or a client that hangs up drops it.
    drop(approval);
    drop(held);

    let settled = async {
        loop {
            let proposal = shown(&app, &token, &waiting).await;
            if proposal["state"] != "approved" {
                return proposal;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    };
    let settled = tokio::time::timeout(std::time::Duration::from_secs(5), settled).await;
    let proposal = settled.expect("the cut-off approval stayed claimed");
    assert_eq!(proposal["state"], "applied", "{proposal}");
    let now = row(&app, &token, grocer).await;
    assert_eq!(now["category_id"], made.groceries.as_str(), "applied");
}

#[tokio::test]
async fn proposals_failed_approval_of_a_deleted_category_fails_the_proposal_with_a_reason() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let grocer = made.rows[0].as_str();
    let doomed = filing(&app, &token, &[grocer], &made.pets).await;
    let path = format!("/categories/{}", made.pets);
    app.api_ok(Method::DELETE, &path, &token, None).await;
    let before = snapshot(&app, &token).await;

    let reply = app
        .api(Method::POST, &approve_path(&doomed), Some(&token), None)
        .await;
    assert_eq!(reply.status, CONFLICT, "failed approval: {}", reply.body);
    let words = "category_id must name a category the budget shows";
    assert!(reply.body.contains(words), "reason in {}", reply.body);

    let failed = shown(&app, &token, &doomed).await;
    assert_eq!(failed["state"], "failed", "{failed}");
    assert_eq!(failed["reason"], words, "{failed}");
    assert!(failed["undo"].is_null(), "nothing to take back: {failed}");
    assert_eq!(failed["decided_by"], "Ada Example", "{failed}");
    let none = json!({"enabled": true, "pending": 0});
    assert_eq!(
        counts(&app, &token).await,
        none,
        "a failed one does not wait"
    );
    assert_eq!(snapshot(&app, &token).await, before, "a failure wrote");

    // Failed is an end: neither decision is taken again.
    for path in [approve_path(&doomed), reject_path(&doomed)] {
        let code = refused(&app, &token, &path, CONFLICT).await;
        assert_eq!(code, "conflict", "after failing: {path}");
    }
}

#[tokio::test]
async fn proposals_nothing_to_change_is_refused_when_it_is_proposed() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let checking = account(&app, &token, "Spending").await;
    let savings = account(&app, &token, "Savings").await;
    let mut moved = entry(&checking, "", -5000);
    moved["transfer_account_id"] = json!(savings);
    let transfer = id(&app.api_made("/transactions", &token, moved).await);
    let payee = row(&app, &token, &made.rows[0]).await["payee_id"].clone();
    let same = rule(payee.as_str().unwrap(), &made.groceries);
    let stored = id(&app.api_made("/rules", &token, same.clone()).await);
    let before = snapshot(&app, &token).await;

    let nothing = [
        (
            "every row skipped",
            json!({"type": "set_category", "transaction_ids": [transfer, "no-such-row"],
                   "category_id": made.groceries}),
        ),
        (
            "the name it has",
            json!({"type": "rename_category", "category_id": made.groceries,
                   "name": "Groceries"}),
        ),
        (
            "the place it has",
            json!({"type": "move_category", "category_id": made.groceries,
                   "group_id": made.food}),
        ),
        (
            "the amount it has",
            json!({"type": "set_budgeted", "month": this_month(),
                   "category_id": made.groceries, "budgeted": 0}),
        ),
        (
            "the rule as it is",
            json!({"type": "update_rule", "rule_id": stored, "rule": same}),
        ),
    ];
    for (case, action) in nothing {
        let data = json!({"action": action, "note": ""});
        let reply = app
            .api(Method::POST, PROPOSALS, Some(&token), Some(data))
            .await;
        assert_eq!(reply.status, CONFLICT, "{case}: {}", reply.body);
    }
    let none = json!({"enabled": true, "pending": 0});
    assert_eq!(counts(&app, &token).await, none, "nothing stored");
    assert_eq!(snapshot(&app, &token).await, before, "a refusal wrote");
}

#[tokio::test]
async fn proposals_malformed_requests_are_refused_as_bad_requests_and_store_nothing() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let grocer = made.rows[0].as_str();
    let filed = json!({
        "type": "set_category", "transaction_ids": [grocer], "category_id": made.groceries,
    });
    let bad = [
        ("unknown type", json!({"action": {"type": "shred"}})),
        ("no type", json!({"action": {"rule_id": "any"}})),
        ("no action", json!({"note": "nothing to do"})),
        (
            "unknown field of an action",
            json!({"action": {"type": "delete_rule", "rule_id": "any", "force": true}}),
        ),
        (
            "unknown field beside the action",
            json!({"action": filed, "note": "", "origin": "person"}),
        ),
        (
            "category_id left out",
            json!({"action": {"type": "set_category", "transaction_ids": [grocer]}}),
        ),
        (
            "no transactions named",
            json!({"action": {"type": "set_category", "transaction_ids": [],
                              "category_id": made.groceries}}),
        ),
        (
            "a negative amount",
            json!({"action": {"type": "set_budgeted", "month": this_month(),
                              "category_id": made.groceries, "budgeted": -1}}),
        ),
        (
            "a month that is not one",
            json!({"action": {"type": "set_budgeted", "month": "next",
                              "category_id": made.groceries, "budgeted": 100}}),
        ),
        (
            "a blank name",
            json!({"action": {"type": "rename_category", "category_id": made.groceries,
                              "name": "  "}}),
        ),
        (
            "a category the budget does not show",
            json!({"action": {"type": "set_category", "transaction_ids": [grocer],
                              "category_id": "no-such-category"}}),
        ),
        (
            "a note of 501 characters",
            json!({"action": filed, "note": "n".repeat(501)}),
        ),
    ];
    for (case, data) in bad {
        let reply = app
            .api(Method::POST, PROPOSALS, Some(&token), Some(data))
            .await;
        assert_eq!(reply.status, BAD, "{case}: {}", reply.body);
    }
    // What the write itself would not find is not found here either.
    let missing = [
        json!({"type": "delete_rule", "rule_id": "no-such-rule"}),
        json!({"type": "rename_category", "category_id": "no-such-category", "name": "Air"}),
        json!({"type": "create_category", "group_id": "no-such-group", "name": "Air"}),
    ];
    for action in missing {
        let data = json!({ "action": action });
        let reply = app
            .api(Method::POST, PROPOSALS, Some(&token), Some(data.clone()))
            .await;
        let not_found = StatusCode::NOT_FOUND;
        assert_eq!(reply.status, not_found, "{data}: {}", reply.body);
    }
    let none = json!({"enabled": true, "pending": 0});
    assert_eq!(counts(&app, &token).await, none, "nothing stored");
}

#[tokio::test]
async fn proposals_note_is_kept_to_500_characters_and_loses_its_control_characters() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let action = |index: usize| {
        json!({
            "type": "set_category", "transaction_ids": [made.rows[index]],
            "category_id": made.groceries,
        })
    };
    let typed = "  seen on\u{7} a\u{1b} corner receipt\n";
    let stored = noted(&app, &token, action(0), typed).await;
    assert_eq!(stored["note"], "seen on a corner receipt", "cleaned note");
    let read = shown(&app, &token, &id(&stored)).await;
    assert_eq!(read["note"], "seen on a corner receipt", "as stored");

    // Markup is text like any other, and exactly 500 characters fit.
    let markup = "<b>look</b> [here](https://example.test)";
    let stored = noted(&app, &token, action(1), markup).await;
    assert_eq!(stored["note"], markup, "markup is kept as text");
    let longest = "é".repeat(500);
    let stored = noted(&app, &token, action(2), &longest).await;
    assert_eq!(stored["note"], longest.as_str(), "500 characters");
    // Left out, the note is empty.
    let bare = json!({"action": {"type": "rename_category", "category_id": made.pets,
                                 "name": "Animals"}});
    let stored = app.api_made(PROPOSALS, &token, bare).await;
    assert_eq!(stored["note"], "", "no note");
}

#[tokio::test]
async fn proposals_reject_ends_a_pending_proposal_and_leaves_the_budget_alone() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let grocer = made.rows[0].as_str();
    let before = snapshot(&app, &token).await;
    let unwanted = filing(&app, &token, &[grocer], &made.groceries).await;

    let decision = rejected(&app, &token, &unwanted).await;
    assert_eq!(keys(&decision), ["pending", "proposal"], "decision shape");
    assert_eq!(decision["pending"], 0, "{decision}");
    let ended = &decision["proposal"];
    assert_eq!(ended["state"], "rejected", "{ended}");
    assert_eq!(ended["decided_by"], "Ada Example", "{ended}");
    assert!(ended["decided_at"].is_i64(), "decided_at of {ended}");
    assert!(ended["undo"].is_null() && ended["reason"].is_null());
    assert_eq!(snapshot(&app, &token).await, before, "a rejection wrote");

    for path in [reject_path(&unwanted), approve_path(&unwanted)] {
        let code = refused(&app, &token, &path, CONFLICT).await;
        assert_eq!(code, "conflict", "decided twice: {path}");
    }
    let still = shown(&app, &token, &unwanted).await;
    assert_eq!(still["state"], "rejected", "{still}");
    assert_eq!(snapshot(&app, &token).await, before, "a refusal wrote");
}

#[tokio::test]
async fn proposals_approve_twice_is_refused_and_applies_once() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let grocer = made.rows[0].as_str();
    let wanted = filing(&app, &token, &[grocer], &made.groceries).await;
    approved(&app, &token, &wanted).await;
    let after = snapshot(&app, &token).await;

    for path in [approve_path(&wanted), reject_path(&wanted)] {
        let code = refused(&app, &token, &path, CONFLICT).await;
        assert_eq!(code, "conflict", "decided twice: {path}");
    }
    let still = shown(&app, &token, &wanted).await;
    assert_eq!(still["state"], "applied", "{still}");
    assert!(still["undo"].is_object(), "the undo is kept: {still}");
    assert_eq!(snapshot(&app, &token).await, after, "a refusal wrote");
}

/// Two approvals of one proposal at the same moment: one applies it, the other is told it
/// was decided, and the transaction it adds is entered once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn proposals_two_approvals_at_once_apply_it_once() {
    let (app, token) = started().await;
    let checking = account(&app, &token, "Checking").await;
    let visit = entry(&checking, "Harbor Vet", -4000);
    let action = json!({"type": "create_transaction", "transaction": visit});
    let wanted = id(&proposed(&app, &token, action).await);
    let path = approve_path(&wanted);
    let (first, second) = tokio::join!(
        app.api(Method::POST, &path, Some(&token), None),
        app.api(Method::POST, &path, Some(&token), None),
    );
    let (won, lost) = if first.status.is_success() {
        (first, second)
    } else {
        (second, first)
    };
    assert!(won.status.is_success(), "{}", won.body);
    assert_eq!(lost.status, CONFLICT, "{}", lost.body);
    assert_eq!(listed(&app, &token).await.len(), 1, "entered once");
    assert_eq!(shown(&app, &token, &wanted).await["state"], "applied");
}

#[tokio::test]
async fn proposals_expired_proposal_cannot_be_decided_and_is_not_counted() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let grocer = made.rows[0].as_str();
    let before = snapshot(&app, &token).await;
    let late = filing(&app, &token, &[grocer], &made.groceries).await;
    let fresh = filing(&app, &token, &[made.rows[1].as_str()], &made.groceries).await;
    let stored = shown(&app, &token, &late).await;
    // Two weeks by default.
    let waits = stored["expires_at"].as_i64().unwrap() - stored["created_at"].as_i64().unwrap();
    assert_eq!(waits, 14 * 24 * 3600, "default wait");

    expire_at(&app, &late, Utc::now() - Duration::minutes(1)).await;
    let one = json!({"enabled": true, "pending": 1});
    assert_eq!(counts(&app, &token).await, one, "only the fresh one waits");
    let ended = shown(&app, &token, &late).await;
    assert_eq!(ended["state"], "expired", "{ended}");
    for path in [approve_path(&late), reject_path(&late)] {
        let code = refused(&app, &token, &path, CONFLICT).await;
        assert_eq!(code, "conflict", "expired: {path}");
    }
    let skipped = app
        .api_ok(
            Method::POST,
            BULK,
            &token,
            Some(decide(&[late.as_str()], "approve")),
        )
        .await;
    assert_eq!(skipped["applied"], 0, "{skipped}");
    let reason = json!([{"id": late, "reason": "not_pending"}]);
    assert_eq!(skipped["skipped"], reason, "{skipped}");
    assert_eq!(snapshot(&app, &token).await, before, "an expired one wrote");

    // The other still applies.
    let decision = approved(&app, &token, &fresh).await;
    assert_eq!(decision["pending"], 0, "{decision}");
}

#[tokio::test]
async fn proposals_max_pending_refuses_one_more_until_one_is_decided() {
    let mut app = TestApp::new().await;
    app.set_proposals(ProposalSettings {
        max_pending: 2,
        ..on()
    });
    let token = household(&app).await;
    let made = budget(&app, &token).await;
    let [first, second, third] = made.rows.each_ref().map(String::as_str);
    let waiting = filing(&app, &token, &[first], &made.groceries).await;
    filing(&app, &token, &[second], &made.groceries).await;

    let action = json!({
        "type": "set_category", "transaction_ids": [third], "category_id": made.groceries,
    });
    let data = json!({"action": action, "note": ""});
    let code = unproposable(&app, &token, data.clone(), CONFLICT).await;
    assert_eq!(code, "conflict", "a third pending proposal");
    let two = json!({"enabled": true, "pending": 2});
    assert_eq!(counts(&app, &token).await, two, "the third was not stored");

    // One decided makes room; one expired does too.
    rejected(&app, &token, &waiting).await;
    let fits = id(&app.api_made(PROPOSALS, &token, data).await);
    expire_at(&app, &fits, Utc::now() - Duration::minutes(1)).await;
    filing(&app, &token, &[first], &made.pets).await;
    assert_eq!(counts(&app, &token).await, two, "two wait again");
}

#[tokio::test]
async fn proposals_counts_follow_what_is_proposed_approved_and_rejected() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let pending = |many: u32| json!({"enabled": true, "pending": many});
    assert_eq!(counts(&app, &token).await, pending(0), "at first");
    assert_eq!(keys(&counts(&app, &token).await), ["enabled", "pending"]);

    let first = filing(&app, &token, &[made.rows[0].as_str()], &made.groceries).await;
    assert_eq!(counts(&app, &token).await, pending(1), "one proposed");
    let second = filing(&app, &token, &[made.rows[1].as_str()], &made.groceries).await;
    let third = filing(&app, &token, &[made.rows[2].as_str()], &made.pets).await;
    assert_eq!(counts(&app, &token).await, pending(3), "three proposed");

    let decision = approved(&app, &token, &first).await;
    assert_eq!(decision["pending"], 2, "after an approval: {decision}");
    assert_eq!(counts(&app, &token).await, pending(2), "one approved");
    let decision = rejected(&app, &token, &second).await;
    assert_eq!(decision["pending"], 1, "after a rejection: {decision}");
    let done = app
        .api_ok(
            Method::POST,
            BULK,
            &token,
            Some(decide(&[third.as_str()], "reject")),
        )
        .await;
    assert_eq!(done["pending"], 0, "after the bulk rejection: {done}");
    assert_eq!(counts(&app, &token).await, pending(0), "all decided");
}
