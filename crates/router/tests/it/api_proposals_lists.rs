//! Many proposals at once through the real router: one decision for several, the page that
//! lists them, the server with the feature off, and the activity log they leave. Every
//! payee, category and amount is invented.

use crate::support::TestApp;
use crate::support::api::{HOME, household, keys};
use crate::support::pages::column;
use crate::support::proposals::{
    NO_PROPOSAL, PROPOSALS, account, approve_path, approved, budget, category, counts, decide,
    entered, file, filing, id, noted, on, refused, reject_path, rejected, row, shown, snapshot,
    started, take_back,
};
use axum::http::{Method, StatusCode};
use fgbudget_handlers::ProposalSettings;
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;
const CONFLICT: StatusCode = StatusCode::CONFLICT;
const BULK: &str = "/proposals/bulk";
const PAGE: &str = "/proposals/page";
const ACTIVITY: &str = "/activity/page";
/// A second budget of ada's, in the test about whose activity a budget lists.
const OTHER: &str = "9a1b2c3d-4e5f-4a6b-8c7d-0e1f2a3b4c7a";

#[tokio::test]
async fn proposals_bulk_approve_applies_what_it_can_and_says_why_it_left_the_rest() {
    let mut app = TestApp::new().await;
    app.set_proposals(on());
    let token = household(&app).await;
    let made = budget(&app, &token).await;
    let checking = account(&app, &token, "Card").await;
    let gone = category(&app, &token, &made.food, "Hobbies").await;
    let [first, second, third] = made.rows.each_ref().map(String::as_str);
    let fourth = entered(&app, &token, &checking, "Lantern Cafe", -900).await;
    let fifth = entered(&app, &token, &checking, "Corner Market", -700).await;

    let good = filing(&app, &token, &[first], &made.groceries).await;
    let also_good = filing(&app, &token, &[second], &made.groceries).await;
    let stale = filing(&app, &token, &[third], &made.groceries).await;
    file(&app, &token, third, &made.pets).await;
    let decided = filing(&app, &token, &[fourth.as_str()], &made.groceries).await;
    rejected(&app, &token, &decided).await;
    let doomed = filing(&app, &token, &[fifth.as_str()], &gone).await;
    let path = format!("/categories/{gone}");
    app.api_ok(Method::DELETE, &path, &token, None).await;

    let named = [
        good.as_str(),
        stale.as_str(),
        decided.as_str(),
        doomed.as_str(),
        NO_PROPOSAL,
        also_good.as_str(),
        good.as_str(),
    ];
    let answer = app
        .api_ok(Method::POST, BULK, &token, Some(decide(&named, "approve")))
        .await;
    assert_eq!(
        keys(&answer),
        ["applied", "pending", "skipped", "undo"],
        "bulk shape"
    );
    // The one named twice is one proposal.
    assert_eq!(answer["applied"], 2, "{answer}");
    let left = json!([
        {"id": stale, "reason": "stale"},
        {"id": decided, "reason": "not_pending"},
        {"id": doomed, "reason": "failed"},
        {"id": NO_PROPOSAL, "reason": "not_found"},
    ]);
    assert_eq!(answer["skipped"], left, "{answer}");
    assert_eq!(answer["pending"], 1, "the stale one still waits: {answer}");
    let undo = answer["undo"].as_array().unwrap();
    assert_eq!(undo.len(), 2, "one undo per applied: {answer}");
    assert_eq!(undo[0]["rows"][0]["id"], first, "in the order applied");
    assert_eq!(undo[1]["rows"][0]["id"], second, "in the order applied");

    for filed in [first, second] {
        let now = row(&app, &token, filed).await;
        assert_eq!(now["category_id"], made.groceries.as_str(), "filed {filed}");
    }
    let now = row(&app, &token, third).await;
    assert_eq!(now["category_id"], made.pets.as_str(), "the stale one");
    let now = row(&app, &token, &fifth).await;
    assert_eq!(now["category_id"], Value::Null, "the failed one");
    let states = [
        (&good, "applied"),
        (&also_good, "applied"),
        (&stale, "pending"),
        (&decided, "rejected"),
        (&doomed, "failed"),
    ];
    for (proposal, state) in states {
        let stored = shown(&app, &token, proposal).await;
        assert_eq!(stored["state"], state, "{proposal}: {stored}");
    }
    let revised = shown(&app, &token, &stale).await;
    assert!(revised["revised_at"].is_i64(), "the stale one was revised");

    // Each undo is the ordinary request that takes one back.
    for one in undo {
        take_back(&app, &token, one).await;
    }
    for restored in [first, second] {
        let now = row(&app, &token, restored).await;
        assert_eq!(now["category_id"], Value::Null, "restored {restored}");
    }

    // Rejecting many: what no longer waits is skipped.
    let named = [stale.as_str(), good.as_str(), NO_PROPOSAL, stale.as_str()];
    let answer = app
        .api_ok(Method::POST, BULK, &token, Some(decide(&named, "reject")))
        .await;
    assert_eq!(answer["applied"], 1, "{answer}");
    let left = json!([
        {"id": good, "reason": "not_pending"},
        {"id": NO_PROPOSAL, "reason": "not_found"},
    ]);
    assert_eq!(answer["skipped"], left, "{answer}");
    assert_eq!(answer["undo"], json!([]), "a rejection has no undo");
    assert_eq!(answer["pending"], 0, "{answer}");

    // More than the server's cap, an empty list and an unknown decision are bad requests.
    app.set_bulk_max_items(2);
    let three = [good.as_str(), stale.as_str(), decided.as_str()];
    let refusals = [
        ("over the cap", decide(&three, "approve")),
        ("no ids", decide(&[], "approve")),
        ("an unknown decision", decide(&[good.as_str()], "shred")),
        (
            "an unknown field",
            json!({"ids": [good], "action": {"type": "reject"}, "force": true}),
        ),
    ];
    for (case, data) in refusals {
        let reply = app.api(Method::POST, BULK, Some(&token), Some(data)).await;
        assert_eq!(reply.status, BAD, "bulk {case}: {}", reply.body);
    }
    let two = [good.as_str(), stale.as_str()];
    let at_cap = app
        .api_ok(Method::POST, BULK, &token, Some(decide(&two, "reject")))
        .await;
    assert_eq!(at_cap["applied"], 0, "at the cap it is taken: {at_cap}");
}

#[tokio::test]
async fn proposals_feature_off_reads_empty_and_refuses_every_action() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let made = budget(&app, &token).await;
    let before = snapshot(&app, &token).await;

    let page = app.api_get(PAGE, &token).await;
    assert_eq!(page, json!({"items": [], "next": null}), "page while off");
    let off = json!({"enabled": false, "pending": 0});
    assert_eq!(counts(&app, &token).await, off, "counts while off");
    let about = app.api(Method::GET, "/about", None, None).await;
    assert_eq!(
        about.json()["data"]["features"]["proposals"],
        false,
        "about while off"
    );

    let action = json!({
        "type": "set_category", "transaction_ids": [made.rows[0]],
        "category_id": made.groceries,
    });
    let acting = [
        (
            Method::POST,
            PROPOSALS.to_owned(),
            Some(json!({"action": action})),
        ),
        (Method::POST, approve_path(NO_PROPOSAL), None),
        (Method::POST, reject_path(NO_PROPOSAL), None),
        (
            Method::POST,
            BULK.to_owned(),
            Some(decide(&[NO_PROPOSAL], "approve")),
        ),
        (Method::GET, format!("{PROPOSALS}/{NO_PROPOSAL}"), None),
    ];
    for (method, path, data) in acting {
        let label = format!("{method} {path}");
        let code = app.api_refused(method, &path, &token, data, CONFLICT).await;
        assert_eq!(code, "feature-disabled", "{label}");
    }
    // The page still checks what it is asked, and the activity log reads as ever.
    app.api_refused(Method::GET, "/proposals/page?size=0", &token, None, BAD)
        .await;
    let activity = app.api_get(ACTIVITY, &token).await;
    assert_eq!(activity, json!({"items": [], "next": null}), "no activity");
    assert_eq!(snapshot(&app, &token).await, before, "a refusal wrote");
}

#[tokio::test]
async fn proposals_feature_switched_off_hides_what_was_stored_until_it_is_on_again() {
    let (mut app, token) = started().await;
    let made = budget(&app, &token).await;
    let waiting = filing(&app, &token, &[made.rows[0].as_str()], &made.groceries).await;

    app.set_proposals(ProposalSettings::default());
    let page = app.api_get(PAGE, &token).await;
    assert_eq!(page["items"], json!([]), "hidden while off");
    let off = json!({"enabled": false, "pending": 0});
    assert_eq!(counts(&app, &token).await, off, "not counted while off");
    let code = refused(&app, &token, &approve_path(&waiting), CONFLICT).await;
    assert_eq!(code, "feature-disabled", "approve while off");

    app.set_proposals(on());
    let page = app.api_get(PAGE, &token).await;
    assert_eq!(
        column(&page["items"].as_array().unwrap().clone(), "id"),
        [waiting]
    );
}

#[tokio::test]
async fn proposals_about_says_whether_proposals_are_on() {
    let (app, token) = started().await;
    let about = app.api(Method::GET, "/about", None, None).await;
    let features = about.json()["data"]["features"].take();
    assert_eq!(features["proposals"], true, "{features}");
    let signed_in = app.api_get("/about", &token).await;
    assert_eq!(signed_in["features"]["proposals"], true, "{signed_in}");
}

#[tokio::test]
async fn proposals_page_walks_newest_first_and_narrows_to_one_state() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let [first, second, third] = made.rows.each_ref().map(String::as_str);
    let oldest = filing(&app, &token, &[first], &made.groceries).await;
    let middle = filing(&app, &token, &[second], &made.groceries).await;
    let newest = filing(&app, &token, &[third], &made.pets).await;

    let page = app.api_get(PAGE, &token).await;
    assert_eq!(keys(&page), ["items", "next"], "page shape");
    assert!(page["next"].is_null(), "one page holds all three");
    assert_eq!(page["items"][0], shown(&app, &token, &newest).await);

    let (rows, pages) = app.pages(PAGE, &token, 1).await;
    let newest_first = [newest.clone(), middle.clone(), oldest.clone()];
    assert_eq!(column(&rows, "id"), newest_first, "one at a time");
    assert_eq!(pages, 3, "three pages of one");
    let (rows, pages) = app.pages(PAGE, &token, 2).await;
    assert_eq!(column(&rows, "id"), newest_first, "two at a time");
    assert_eq!(pages, 2, "two pages of two");

    rejected(&app, &token, &middle).await;
    approved(&app, &token, &oldest).await;
    let narrowed = |state: &str| format!("{PAGE}?state={state}");
    let (rows, _) = app.pages(&narrowed("pending"), &token, 1).await;
    assert_eq!(
        column(&rows, "id"),
        std::slice::from_ref(&newest),
        "pending"
    );
    let (rows, _) = app.pages(&narrowed("rejected"), &token, 1).await;
    assert_eq!(
        column(&rows, "id"),
        std::slice::from_ref(&middle),
        "rejected"
    );
    let (rows, _) = app.pages(&narrowed("applied"), &token, 1).await;
    assert_eq!(
        column(&rows, "id"),
        std::slice::from_ref(&oldest),
        "applied"
    );
    assert_eq!(rows[0]["undo"]["type"], "restore_transactions");
    let (rows, _) = app.pages(&narrowed("failed"), &token, 1).await;
    assert_eq!(rows.len(), 0, "none failed");
    // Every state is still listed when none is asked for.
    let (rows, _) = app.pages(PAGE, &token, 50).await;
    assert_eq!(column(&rows, "id"), newest_first, "all states");

    app.ensure_page_checks(PAGE, &token, 501).await;
    for asked in ["?state=shredded", "?kind=set_category"] {
        let path = format!("{PAGE}{asked}");
        app.api_refused(Method::GET, &path, &token, None, BAD).await;
    }
}

#[tokio::test]
async fn activity_log_lists_what_proposals_did_newest_first_without_a_word_of_the_budget() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let [first, second, third] = made.rows.each_ref().map(String::as_str);
    let note = "matches the corner receipt";
    let file_action = |transaction: &str, category: &str| json!({"type": "set_category", "transaction_ids": [transaction], "category_id": category});
    let wanted = id(&noted(&app, &token, file_action(first, &made.groceries), note).await);
    let unwanted = id(&noted(&app, &token, file_action(second, &made.groceries), note).await);
    let doomed = id(&noted(&app, &token, file_action(third, &made.pets), note).await);
    approved(&app, &token, &wanted).await;
    rejected(&app, &token, &unwanted).await;
    let path = format!("/categories/{}", made.pets);
    app.api_ok(Method::DELETE, &path, &token, None).await;
    refused(&app, &token, &approve_path(&doomed), CONFLICT).await;

    let page = app.api_get(ACTIVITY, &token).await;
    assert_eq!(keys(&page), ["items", "next"], "page shape");
    let items = page["items"].as_array().unwrap();
    let shape = ["action", "actor", "at", "detail", "id", "subject", "user"];
    assert_eq!(keys(&items[0]), shape, "entry shape");
    let did: Vec<(String, String)> = items
        .iter()
        .map(|entry| {
            let text = |field: &str| entry[field].as_str().unwrap().to_owned();
            (text("action"), text("subject"))
        })
        .collect();
    let expected = [
        ("proposal.failed", &doomed),
        ("proposal.rejected", &unwanted),
        ("proposal.applied", &wanted),
        ("proposal.created", &doomed),
        ("proposal.created", &unwanted),
        ("proposal.created", &wanted),
    ];
    let expected: Vec<(String, String)> = expected
        .iter()
        .map(|(action, subject)| ((*action).to_owned(), (*subject).clone()))
        .collect();
    assert_eq!(did, expected, "newest first");
    for entry in items {
        assert_eq!(entry["actor"], "person", "{entry}");
        assert_eq!(entry["user"], "Ada Example", "{entry}");
        assert_eq!(entry["detail"]["kind"], "set_category", "{entry}");
        assert!(entry["at"].is_i64() && entry["id"].is_i64(), "{entry}");
    }
    // A creation counts what it would change; ids only ever go down the list.
    assert_eq!(
        items[5]["detail"],
        json!({"kind": "set_category", "affected": 1})
    );
    assert_eq!(items[0]["detail"], json!({"kind": "set_category"}));
    let ids: Vec<i64> = items
        .iter()
        .map(|entry| entry["id"].as_i64().unwrap())
        .collect();
    assert!(ids.windows(2).all(|pair| pair[0] > pair[1]), "{ids:?}");

    // Ids, a code and counts: nothing a row or a proposer says.
    let whole = app
        .api(Method::GET, ACTIVITY, Some(&token), None)
        .await
        .body;
    let said = [
        note,
        "Pelican Grocery",
        "Fernhill Market",
        "Harbor Vet",
        "Groceries",
        "Pets",
    ];
    for words in said {
        assert!(!whole.contains(words), "the log says {words:?}: {whole}");
    }

    let (rows, pages) = app.pages(ACTIVITY, &token, 2).await;
    assert_eq!(rows, *items, "two at a time");
    assert_eq!(pages, 3, "three pages of two");
    let (rows, pages) = app.pages(ACTIVITY, &token, 4).await;
    assert_eq!((rows.len(), pages), (6, 2), "four at a time");
    app.ensure_page_checks(ACTIVITY, &token, 501).await;

    // Another budget of hers lists none of it.
    app.uploaded(&token, OTHER).await;
    let other = app
        .api_get(&format!("{ACTIVITY}?budget={OTHER}"), &token)
        .await;
    assert_eq!(
        other,
        json!({"items": [], "next": null}),
        "the other budget"
    );
    let home = app
        .api_get(&format!("{ACTIVITY}?budget={HOME}"), &token)
        .await;
    assert_eq!(home["items"].as_array().unwrap().len(), 6, "this budget");
}
