//! Received mail through the real router: the switched-off answers, who may write, a message
//! matched, one made into a transaction and taken back, rules, a proposal, a receipt and a
//! kept file.
//! Every sender, merchant and amount is invented.

use crate::support;
use crate::support::TestApp;
use crate::support::api::{HOME, household};
use crate::support::mail::{
    MailDesk, NO_MAIL, PAGE, RECEIPT, RULES, RULES_PAGE, SUMMARY, details, mail_on, mail_reading,
    message, pasted, reader, rule, rule_of, set_account,
};
use crate::support::proposals::{account, category, entered, file, group, on, row};
use axum::body::Body;
use axum::http::header::{
    AUTHORIZATION, CONTENT_DISPOSITION, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{Method, Request, StatusCode};
use fgbudget_bridge_fixtures::{FakeModel, SENDER, mail_with_file};
use fgbudget_handlers_mail::wish::{file_wish, recover};
use fgbudget_mail_intake::Wish;
use serde_json::{Value, json};

const OFF: StatusCode = StatusCode::CONFLICT;
const GROCER: &str = "orders@pelicangrocery.test";
const CAFE: &str = "hello@cornercafe.test";
const OTHER: &str = "9a1b2c3d-4e5f-4a6b-8c7d-0e1f2a3b4c61";

/// Every write of the feature, each with a body that passes validation.
fn writes() -> Vec<(Method, String, Option<Value>)> {
    let paste = json!({"subject": "Receipt", "text": "Total 1.00"});
    let new_rule = rule_of("sender_is", GROCER, json!({"ignore": true}));
    vec![
        (Method::POST, "/mail".to_owned(), Some(paste)),
        (
            Method::POST,
            "/mail/bulk".to_owned(),
            Some(json!({"ids": [NO_MAIL], "action": "ignore"})),
        ),
        (
            Method::PUT,
            "/mail/settings".to_owned(),
            Some(json!({"account_id": null})),
        ),
        (
            Method::PATCH,
            message(NO_MAIL),
            Some(json!({"merchant": "x"})),
        ),
        (Method::DELETE, message(NO_MAIL), None),
        (
            Method::POST,
            format!("{}/assign", message(NO_MAIL)),
            Some(json!({"transaction_id": NO_MAIL})),
        ),
        (Method::POST, format!("{}/create", message(NO_MAIL)), None),
        (Method::POST, format!("{}/undo", message(NO_MAIL)), None),
        (Method::POST, RULES.to_owned(), Some(new_rule)),
        (Method::PATCH, rule(NO_MAIL), Some(json!({"name": "x"}))),
        (Method::DELETE, rule(NO_MAIL), None),
        (
            Method::POST,
            format!("{}/move", rule(NO_MAIL)),
            Some(json!({"position": 0})),
        ),
    ]
}

async fn started() -> (TestApp, String, MailDesk) {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let desk = mail_on(&mut app).await;
    (app, token, desk)
}

#[tokio::test]
async fn mail_off_reads_answer_empty_and_everything_else_is_feature_disabled() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let empty = json!({"items": [], "next": null});
    let summary = app.api_get(SUMMARY, &token).await;
    assert_eq!(
        (summary["enabled"].clone(), summary["pending"].clone()),
        (json!(false), json!(0))
    );
    assert_eq!(app.api_get(PAGE, &token).await, empty);
    assert_eq!(app.api_get(RULES_PAGE, &token).await, empty);
    for (method, path, data) in writes() {
        let code = app
            .api_refused(method.clone(), &path, &token, data, OFF)
            .await;
        assert_eq!(code, "feature-disabled", "{method} {path}");
    }
    let test =
        json!({"conditions": [{"kind": "sender_is", "value": GROCER}], "message_id": NO_MAIL});
    app.api_refused(Method::POST, "/mail/rules/test", &token, Some(test), OFF)
        .await;
    app.api_refused(Method::GET, &message(NO_MAIL), &token, None, OFF)
        .await;
    // Details read empty beside a real transaction and are refused for a missing one.
    let checking = account(&app, &token, "Checking").await;
    let row = entered(&app, &token, &checking, "Pelican Grocery", -1240).await;
    let shown = app.api_get(&details(&row), &token).await;
    assert_eq!(
        (shown["text"].clone(), shown["mail_id"].clone()),
        (json!(""), json!(null))
    );
    let put = Some(json!({"text": "Kept"}));
    app.api_refused(Method::PUT, &details(&row), &token, put, OFF)
        .await;
    app.api_refused(
        Method::GET,
        &details(NO_MAIL),
        &token,
        None,
        StatusCode::NOT_FOUND,
    )
    .await;
}

#[tokio::test]
async fn only_a_signed_in_person_acts_on_mail_and_a_key_still_reads() {
    let (app, token, _desk) = started().await;
    let key = app.key(&token, false).await;
    for (method, path, data) in writes() {
        let code = app
            .api_refused(method.clone(), &path, &key, data, StatusCode::FORBIDDEN)
            .await;
        assert_eq!(code, "unauthorized", "{method} {path}");
    }
    let summary = app.api_get(SUMMARY, &key).await;
    assert_eq!(summary["enabled"], true);
    assert_eq!(summary["address"], "mail@in.example.test");
    assert_eq!(summary["receives_forwarded_mail"], true);
    assert_eq!(summary["is_model_on"], false);
    // A transaction's details are a note beside it: a writing key may keep one.
    let checking = account(&app, &token, "Checking").await;
    let row = entered(&app, &token, &checking, "Pelican Grocery", -1240).await;
    let kept = app
        .api_ok(
            Method::PUT,
            &details(&row),
            &key,
            Some(json!({"text": "Gift"})),
        )
        .await;
    assert_eq!(kept["text"], "Gift");
    let long = Some(json!({"text": "x".repeat(20_001)}));
    app.api_refused(
        Method::PUT,
        &details(&row),
        &key,
        long,
        StatusCode::BAD_REQUEST,
    )
    .await;
}

#[tokio::test]
async fn pasted_mail_is_matched_or_made_into_a_transaction_that_can_be_taken_back() {
    let (app, token, _desk) = started().await;
    let checking = account(&app, &token, "Checking").await;
    let purchase = entered(&app, &token, &checking, "Pelican Grocery", -1240).await;
    let matched = pasted(&app, &token, GROCER, RECEIPT).await;
    let shown = &matched["message"];
    assert_eq!(shown["state"], "matched", "{matched}");
    assert_eq!(shown["transaction_id"], purchase.as_str());
    assert_eq!(
        (shown["amount"].clone(), shown["order_number"].clone()),
        (json!(-1240), json!("PG-10442"))
    );
    let listed = row(&app, &token, &purchase).await;
    assert_eq!(listed["mail_id"], shown["id"]);
    let noted = app.api_get(&details(&purchase), &token).await;
    assert!(
        noted["text"].as_str().unwrap().contains("PG-10442"),
        "{noted}"
    );
    assert_eq!(noted["mail_id"], shown["id"]);

    // Unmatched mail waits until a person creates its transaction.
    let cafe = "Thanks for stopping by.\nTotal $33.10\n";
    let waiting = pasted(&app, &token, CAFE, cafe).await;
    assert_eq!(
        (
            waiting["message"]["state"].clone(),
            waiting["message"]["reason"].clone()
        ),
        (json!("attention"), json!("no_match"))
    );
    let id = waiting["message"]["id"].as_str().unwrap().to_owned();
    set_account(&app, &token, &checking).await;
    let made = app
        .api_ok(
            Method::POST,
            &format!("{}/create", message(&id)),
            &token,
            None,
        )
        .await;
    assert_eq!(
        (
            made["message"]["state"].clone(),
            made["is_undoable"].clone()
        ),
        (json!("created"), json!(true))
    );
    let made_id = made["message"]["transaction_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let made_row = row(&app, &token, &made_id).await;
    assert_eq!(
        (made_row["amount"].clone(), made_row["cleared"].clone()),
        (json!(-3310), json!(false))
    );
    let undone = app
        .api_ok(
            Method::POST,
            &format!("{}/undo", message(&id)),
            &token,
            None,
        )
        .await;
    assert_eq!(undone["message"]["reason"], "undone");
    let page = app.api_get("/transactions?size=500", &token).await;
    assert!(
        !page.to_string().contains(&made_id),
        "the made transaction is gone"
    );
    let again = Method::POST;
    app.api_refused(again, &format!("{}/undo", message(&id)), &token, None, OFF)
        .await;

    // A person's correction stays theirs; the message can be set aside and deleted.
    let patch = Some(json!({"merchant": "Corner Cafe", "date": "2026-03-08"}));
    let corrected = app
        .api_ok(Method::PATCH, &message(&id), &token, patch)
        .await;
    assert_eq!(
        (
            corrected["message"]["merchant"].clone(),
            corrected["message"]["merchant_by"].clone()
        ),
        (json!("Corner Cafe"), json!("person"))
    );
    let bad_day = Some(json!({"date": "2026-02-30"}));
    app.api_refused(
        Method::PATCH,
        &message(&id),
        &token,
        bad_day,
        StatusCode::BAD_REQUEST,
    )
    .await;
    let bulk = json!({"ids": [id.clone(), NO_MAIL], "action": "ignore"});
    let done = app
        .api_ok(Method::POST, "/mail/bulk", &token, Some(bulk))
        .await;
    assert_eq!(
        (done["changed"].clone(), done["skipped"][0]["id"].clone()),
        (json!(1), json!(NO_MAIL))
    );
    let ignored = app.api_get(&format!("{PAGE}?state=ignored"), &token).await;
    assert_eq!(ignored["items"][0]["ignored_by"], "person");
    app.api_ok(Method::DELETE, &message(&id), &token, None)
        .await;
    app.api_refused(
        Method::GET,
        &message(&id),
        &token,
        None,
        StatusCode::NOT_FOUND,
    )
    .await;
}

#[tokio::test]
async fn mail_rules_keep_their_order_and_are_tested_against_a_stored_message() {
    let (app, token, _desk) = started().await;
    let stored = pasted(&app, &token, GROCER, RECEIPT).await;
    let stored = stored["message"]["id"].as_str().unwrap().to_owned();
    let first = app
        .api_made(
            RULES,
            &token,
            rule_of("sender_ends_with", "pelicangrocery.test", json!({})),
        )
        .await;
    let second = app
        .api_made(
            RULES,
            &token,
            rule_of("subject_contains", "receipt", json!({"ignore": true})),
        )
        .await;
    let second_id = second["id"].as_str().unwrap();
    app.api_ok(
        Method::POST,
        &format!("{}/move", rule(second_id)),
        &token,
        Some(json!({"position": 0})),
    )
    .await;
    let page = app.api_get(RULES_PAGE, &token).await;
    let order: Vec<&str> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| rule["id"].as_str().unwrap())
        .collect();
    assert_eq!(order, [second_id, first["id"].as_str().unwrap()]);
    let renamed = app
        .api_ok(
            Method::PATCH,
            &rule(second_id),
            &token,
            Some(json!({"name": "Newsletters"})),
        )
        .await;
    assert_eq!(renamed["name"], "Newsletters");
    // A rule naming a category the budget does not have is refused before it is kept.
    let missing = rule_of("sender_is", GROCER, json!({"category_id": NO_MAIL}));
    app.api_refused(
        Method::POST,
        RULES,
        &token,
        Some(missing),
        StatusCode::NOT_FOUND,
    )
    .await;

    let test = |conditions: Value| json!({"conditions": conditions, "message_id": stored});
    let both = json!([{"kind": "sender_ends_with", "value": "pelicangrocery.test"}, {"kind": "subject_matches", "value": "^bank"}]);
    let answer = app
        .api_ok(Method::POST, "/mail/rules/test", &token, Some(test(both)))
        .await;
    assert_eq!(
        answer,
        json!({"is_match": false, "conditions": [true, false]})
    );
    let broken = json!([{"kind": "subject_matches", "value": "(unclosed"}]);
    app.api_refused(
        Method::POST,
        "/mail/rules/test",
        &token,
        Some(test(broken)),
        StatusCode::BAD_REQUEST,
    )
    .await;
    app.api_ok(Method::DELETE, &rule(second_id), &token, None)
        .await;
    app.api_refused(
        Method::GET,
        &rule(second_id),
        &token,
        None,
        StatusCode::NOT_FOUND,
    )
    .await;
}

#[tokio::test]
async fn a_rule_category_for_a_categorized_transaction_waits_as_a_proposal() {
    let (mut app, token, mut desk) = started().await;
    let mut settings = on();
    settings.max_pending = 1;
    app.set_proposals(settings);
    let checking = account(&app, &token, "Checking").await;
    let spending = group(&app, &token, "Spending").await;
    let (food, pets) = (
        category(&app, &token, &spending, "Food").await,
        category(&app, &token, &spending, "Pets").await,
    );
    let purchase = entered(&app, &token, &checking, "Pelican Grocery", -1240).await;
    file(&app, &token, &purchase, &pets).await;
    let occupied = support::proposals::filing(&app, &token, &[&purchase], &food).await;
    let filing = rule_of(
        "sender_ends_with",
        "pelicangrocery.test",
        json!({ "category_id": food }),
    );
    app.api_made(RULES, &token, filing).await;
    let matched = pasted(&app, &token, GROCER, RECEIPT).await;
    let id = matched["message"]["id"].as_str().unwrap().to_owned();
    let wish = desk
        .wishes
        .try_recv()
        .expect("the rule asks for its category");
    let refused = file_wish(&app.state, wish.clone()).await.unwrap_err();
    assert_eq!(refused.status(), 409, "the budget is at its pending limit");
    support::proposals::rejected(&app, &token, &occupied).await;
    let another = entered(&app, &token, &checking, "Other counter", -1240).await;
    app.api_ok(
        Method::POST,
        &format!("{}/assign", message(&id)),
        &token,
        Some(json!({"transaction_id": another})),
    )
    .await;
    // Deliver the first tie late and lose the new notification at shutdown.
    file_wish(&app.state, wish).await.unwrap();
    assert!(
        app.api_get("/proposals/page?state=pending", &token).await["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let _lost = desk
        .wishes
        .try_recv()
        .expect("the corrected tie requested its own follow-up");
    let ((), ()) = tokio::join!(recover(&app.state), recover(&app.state));
    let proposals = app.api_get("/proposals/page?state=pending", &token).await;
    let proposal = &proposals["items"][0];
    assert_eq!(proposal["action"]["transaction_ids"], json!([another]));
    assert_eq!(
        (proposal["origin"].clone(), proposal["origin_ref"].clone()),
        (json!("mail"), json!(id))
    );
    assert_eq!(
        row(&app, &token, &purchase).await["category_id"],
        pets.as_str(),
        "never written"
    );
    let shown = app.api_get(&message(&id), &token).await;
    assert_eq!(shown["message"]["proposal_id"], proposal["id"]);
    // Reading it again asks for nothing more: one proposal per message.
    let again = json!({"ids": [id], "action": "reprocess"});
    app.api_ok(Method::POST, "/mail/bulk", &token, Some(again))
        .await;
    if let Ok(wish) = desk.wishes.try_recv() {
        file_wish(&app.state, wish).await.unwrap();
    }
    let after = app.api_get("/proposals/page?state=pending", &token).await;
    assert_eq!(after["items"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn lines_that_add_up_offer_a_split_and_not_a_match_unties_the_message() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let model = FakeModel::start().await;
    let mut desk = mail_reading(&mut app, Some(reader(&model))).await;
    model.reply(
        "mail_reading",
        json!({
            "is_purchase": true, "is_refund": false, "merchant": "Pelican Grocery",
            "total": "12.40", "currency": "USD", "date": null, "order_number": "PG-10442",
            "lines": [{"text": "Oat milk", "amount": "6.98"},
                      {"text": "Sourdough loaf", "amount": "4.50"}],
            "charges": [{"text": "Bag fee", "amount": "0.92"}],
        }),
    );
    let checking = account(&app, &token, "Checking").await;
    let purchase = entered(&app, &token, &checking, "Pelican Grocery", -1240).await;
    let itemized = RECEIPT.replace("Total $12.40", "Bag fee 0.92\nTotal $12.40");
    let matched = pasted(&app, &token, GROCER, &itemized).await;
    assert_eq!(matched["message"]["state"], "matched", "{matched}");
    let id = matched["message"]["id"].as_str().unwrap().to_owned();
    let wish = desk.wishes.try_recv().expect("the split is offered");
    assert!(matches!(&wish, Wish::Receipt(_)), "{wish:?}");
    recover(&app.state).await;
    file_wish(&app.state, wish.clone()).await.unwrap();
    let page = app.api_get("/inbox/page?kind=receipt", &token).await;
    let items = page["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "offered once: {page}");
    let item = &items[0];
    assert_eq!(item["transaction"]["id"], purchase.as_str());
    assert_eq!(matched["message"]["merchant_by"], "pattern");
    assert_eq!(item["receipt"]["merchant"], matched["message"]["merchant"]);
    assert_eq!(item["receipt"]["total"], 1240);
    let path = format!("/inbox/{}/resolution", item["id"].as_str().unwrap());
    let reject = json!({"action": "reject_receipt"});
    app.api_ok(Method::POST, &path, &token, Some(reject)).await;
    file_wish(&app.state, wish).await.unwrap();
    recover(&app.state).await;
    let page = app.api_get("/inbox/page?kind=receipt", &token).await;
    assert_eq!(page["items"].as_array().unwrap().len(), 0);
    let shown = app.api_get(&message(&id), &token).await;
    assert_eq!(
        (
            shown["message"]["state"].clone(),
            shown["message"]["reason"].clone()
        ),
        (json!("attention"), json!("not_a_match"))
    );
    assert_eq!(shown["message"]["transaction_id"], json!(null));
    // Read again, it never goes back to the transaction a person said it is not about.
    let again = json!({"ids": [id], "action": "reprocess"});
    app.api_ok(Method::POST, "/mail/bulk", &token, Some(again))
        .await;
    let shown = app.api_get(&message(&id), &token).await;
    assert_eq!(shown["message"]["transaction_id"], json!(null), "{shown}");
    assert_eq!(shown["message"]["reason"], "no_match");
}

#[tokio::test]
async fn a_split_offer_closes_when_its_message_moves_or_goes() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let model = FakeModel::start().await;
    let mut desk = mail_reading(&mut app, Some(reader(&model))).await;
    model.reply(
        "mail_reading",
        json!({
            "is_purchase": true, "is_refund": false, "merchant": "Pelican Grocery",
            "total": "12.40", "currency": "USD", "date": null, "order_number": "PG-10442",
            "lines": [{"text": "Oat milk", "amount": "6.98"},
                      {"text": "Sourdough loaf", "amount": "4.50"}],
            "charges": [{"text": "Bag fee", "amount": "0.92"}],
        }),
    );
    let checking = account(&app, &token, "Checking").await;
    let first = entered(&app, &token, &checking, "Pelican Grocery", -1240).await;
    let itemized = RECEIPT.replace("Total $12.40", "Bag fee 0.92\nTotal $12.40");
    let matched = pasted(&app, &token, GROCER, &itemized).await;
    assert_eq!(matched["message"]["state"], "matched", "{matched}");
    let id = matched["message"]["id"].as_str().unwrap().to_owned();
    recover(&app.state).await;
    file_wish(&app.state, desk.wishes.try_recv().expect("an offer"))
        .await
        .unwrap();
    let offered = |page: Value| -> Vec<String> {
        let items = page["items"].as_array().unwrap().iter();
        items
            .map(|item| item["transaction"]["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let page = app.api_get("/inbox/page?kind=receipt", &token).await;
    assert_eq!(offered(page), std::slice::from_ref(&first));
    // The same charge twice: a person ties the message to the other one.
    let second = entered(&app, &token, &checking, "Pelican Grocery", -1240).await;
    let assign = Some(json!({"transaction_id": &second}));
    let path = format!("{}/assign", message(&id));
    app.api_ok(Method::POST, &path, &token, assign).await;
    while let Ok(wish) = desk.wishes.try_recv() {
        file_wish(&app.state, wish).await.unwrap();
    }
    recover(&app.state).await;
    let page = app.api_get("/inbox/page?kind=receipt", &token).await;
    assert_eq!(offered(page), [second]);
    app.api_ok(Method::DELETE, &message(&id), &token, None)
        .await;
    let page = app.api_get("/inbox/page?kind=receipt", &token).await;
    assert!(offered(page).is_empty());
}

#[tokio::test]
async fn mail_from_the_bucket_keeps_its_file_as_a_download_and_no_other_budget_sees_it() {
    let (app, token, desk) = started().await;
    let png: &[u8] = b"\x89PNG\r\n\x1a\ninvented";
    desk.deliver(
        "m1",
        mail_with_file(SENDER, "m1", RECEIPT, ("re ceipt<1>.png", "image/png", png)),
    );
    desk.deliver(
        "m2",
        mail_with_file(
            SENDER,
            "m2",
            RECEIPT,
            ("page.html", "text/html", b"<script>"),
        ),
    );
    desk.run().await;
    let page = app.api_get(PAGE, &token).await;
    let ids: Vec<String> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids.len(), 2, "{page}");
    let path = |id: &str| format!("/api/v1{}/attachments/0?budget={HOME}", message(id));
    let mut served = 0;
    for id in &ids {
        let shown = app.api_get(&message(id), &token).await;
        let file = &shown["attachments"][0];
        let request = Request::get(path(id)).header(AUTHORIZATION, format!("Bearer {token}"));
        let reply = app.send_raw(request.body(Body::empty()).unwrap()).await;
        if file["is_kept"] == true {
            served += 1;
            assert_eq!(reply.status, StatusCode::OK);
            assert_eq!(reply.headers[CONTENT_TYPE], "image/png");
            assert_eq!(
                reply.headers[CONTENT_DISPOSITION],
                "attachment; filename=\"receipt1.png\""
            );
            assert_eq!(reply.headers[X_CONTENT_TYPE_OPTIONS], "nosniff");
        } else {
            assert_eq!(
                reply.status,
                StatusCode::NOT_FOUND,
                "a page is never kept or served"
            );
        }
    }
    assert_eq!(served, 1);
    // Another person's budget has no such message, and hers is not reachable by its id.
    let new = json!({"userName": "cy", "displayName": "Cy", "role": "BASIC", "enabled": true});
    assert_eq!(
        app.post("/admin/users", Some(&token), new).await.status,
        StatusCode::OK
    );
    let cy = app
        .sign_in(json!({"sub": "88bb", "preferred_username": "cy"}))
        .await;
    app.uploaded(&cy, OTHER).await;
    let elsewhere = format!("{}?budget={OTHER}", message(&ids[0]));
    app.api_refused(Method::GET, &elsewhere, &cy, None, StatusCode::NOT_FOUND)
        .await;
    let theirs = format!("{}?budget={HOME}", message(&ids[0]));
    app.api_refused(Method::GET, &theirs, &cy, None, StatusCode::NOT_FOUND)
        .await;
}

#[tokio::test]
async fn running_a_message_again_leaves_a_settled_one_alone_and_repeats_nothing() {
    let (app, token, _desk) = started().await;
    let checking = account(&app, &token, "Checking").await;
    let purchase = entered(&app, &token, &checking, "Pelican Grocery", -1240).await;
    let matched = pasted(&app, &token, GROCER, RECEIPT).await;
    assert_eq!(matched["message"]["state"], "matched", "{matched}");
    let settled = matched["message"]["id"].as_str().unwrap().to_owned();
    let waiting = pasted(&app, &token, CAFE, "Thanks for stopping by.\n").await;
    assert_eq!(waiting["message"]["reason"], "no_amount", "{waiting}");
    let open = waiting["message"]["id"].as_str().unwrap().to_owned();
    let again = |ids: &[&str]| Some(json!({"ids": ids, "action": "reprocess"}));

    // A matched message keeps its transaction, and an unknown id is named, not an error.
    let done = app
        .api_ok(
            Method::POST,
            "/mail/bulk",
            &token,
            again(&[&settled, NO_MAIL]),
        )
        .await;
    assert_eq!(done["changed"], 0, "{done}");
    let mut left: Vec<&str> = done["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|skip| skip["id"].as_str().unwrap())
        .collect();
    left.sort_unstable();
    // The message's id is random: which of the two sorts first changes from run to run.
    let mut both = [NO_MAIL, settled.as_str()];
    both.sort_unstable();
    assert_eq!(left, both);
    let shown = app.api_get(&message(&settled), &token).await;
    assert_eq!(
        (
            &shown["message"]["state"],
            &shown["message"]["transaction_id"]
        ),
        (&json!("matched"), &json!(purchase))
    );

    // A waiting message is read each time it is asked, and stays one message with no transaction.
    for _ in 0..2 {
        let done = app
            .api_ok(Method::POST, "/mail/bulk", &token, again(&[&open]))
            .await;
        assert_eq!(
            (&done["changed"], &done["skipped"]),
            (&json!(1), &json!([]))
        );
    }
    let shown = app.api_get(&message(&open), &token).await;
    assert_eq!(
        (
            &shown["message"]["reason"],
            &shown["message"]["transaction_id"]
        ),
        (&json!("no_amount"), &json!(null))
    );
    let page = app.api_get(PAGE, &token).await;
    assert_eq!(page["items"].as_array().unwrap().len(), 2, "{page}");

    // An id that is not one is refused before anything is looked up.
    let too_long = "x".repeat(129);
    for malformed in ["", "bad\u{0}id", too_long.as_str()] {
        let data = again(&[malformed]);
        app.api_refused(
            Method::POST,
            "/mail/bulk",
            &token,
            data,
            StatusCode::BAD_REQUEST,
        )
        .await;
    }
    // Another person's budget does not hold the message, so asking there reads nothing.
    let new = json!({"userName": "cy", "displayName": "Cy", "role": "BASIC", "enabled": true});
    assert_eq!(
        app.post("/admin/users", Some(&token), new).await.status,
        StatusCode::OK
    );
    let cy = app
        .sign_in(json!({"sub": "88bb", "preferred_username": "cy"}))
        .await;
    app.uploaded(&cy, OTHER).await;
    let elsewhere = format!("/mail/bulk?budget={OTHER}");
    let done = app
        .api_ok(Method::POST, &elsewhere, &cy, again(&[&open]))
        .await;
    assert_eq!(
        (&done["changed"], &done["skipped"][0]["reason"]),
        (&json!(0), &json!("Not found"))
    );
    let theirs = format!("/mail/bulk?budget={HOME}");
    assert!(
        !app.api(Method::POST, &theirs, Some(&cy), again(&[&open]))
            .await
            .status
            .is_success()
    );
}
