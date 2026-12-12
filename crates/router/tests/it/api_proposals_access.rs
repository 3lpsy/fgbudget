//! Who may propose, decide and read the log, through the real router: no credential, a
//! stranger to the budget, another budget's proposal, a member who is not an admin, an admin
//! who is not a member, a key that only reads, a key that writes, and the web UI's cookie
//! without the header that marks its own requests. Everyone is invented.

use crate::support;
use crate::support::api::HOME;
use crate::support::proposals::{
    NO_PROPOSAL, PROPOSALS, approve_path, approved, budget, counts, decide, filing, id, on,
    reject_path, row, shown, snapshot, started,
};
use crate::support::{PUBLIC_URL, Reply, TestApp, three_users};
use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, SET_COOKIE};
use axum::http::{Method, Request, StatusCode};
use fgbudget_handlers::ProposalSettings;
use serde_json::{Value, json};

const DENIED: StatusCode = StatusCode::FORBIDDEN;
const MISSING: StatusCode = StatusCode::NOT_FOUND;
const BULK: &str = "/proposals/bulk";
const PAGE: &str = "/proposals/page";
const COUNTS: &str = "/proposals/counts";
const ACTIVITY: &str = "/activity/page";
/// Cy's own budget.
const OTHER: &str = "9a1b2c3d-4e5f-4a6b-8c7d-0e1f2a3b4c7b";
const MARKER: (&str, &str) = ("x-fgbudget-request", "1");
const OWN_ORIGIN: (&str, &str) = ("origin", PUBLIC_URL);

/// Every route of the feature, aimed at one proposal, with a body where one is read.
fn every_route(proposal: &str, action: &Value) -> Vec<(Method, String, Option<Value>)> {
    let (get, post) = (Method::GET, Method::POST);
    vec![
        (get.clone(), PAGE.to_owned(), None),
        (get.clone(), COUNTS.to_owned(), None),
        (get.clone(), format!("{PROPOSALS}/{proposal}"), None),
        (get, ACTIVITY.to_owned(), None),
        (
            post.clone(),
            PROPOSALS.to_owned(),
            Some(json!({ "action": action })),
        ),
        (post.clone(), approve_path(proposal), None),
        (post.clone(), reject_path(proposal), None),
        (
            post.clone(),
            BULK.to_owned(),
            Some(decide(&[proposal], "approve")),
        ),
        (post, BULK.to_owned(), Some(decide(&[proposal], "reject"))),
    ]
}

/// The ones that write: the last five of `every_route`.
fn writing(proposal: &str, action: &Value) -> Vec<(Method, String, Option<Value>)> {
    let all = every_route(proposal, action);
    all.into_iter()
        .filter(|(method, _, _)| *method == Method::POST)
        .collect()
}

fn in_budget(path: &str, budget: &str) -> String {
    format!("{path}?budget={budget}")
}

/// The code of a refusal's first error.
fn code(reply: &Reply) -> String {
    let errors = reply.json()["errors"].take();
    let first = errors.as_object().unwrap().values().next().unwrap().clone();
    first[0]["code"].as_str().unwrap().to_owned()
}

/// One request with these headers and, when there is `data`, the API's JSON envelope.
async fn ask(
    app: &TestApp,
    method: Method,
    path: &str,
    headers: &[(&str, &str)],
    data: Option<Value>,
) -> Reply {
    let mut request = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"));
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let body = match data {
        Some(data) => {
            request = request.header(CONTENT_TYPE, "application/json");
            Body::from(json!({ "data": data }).to_string())
        }
        None => Body::empty(),
    };
    app.send(request.body(body).unwrap()).await
}

#[tokio::test]
async fn proposals_authz_no_credential_is_unauthenticated_on_every_route() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let waiting = filing(&app, &token, &[made.rows[0].as_str()], &made.groceries).await;
    let action = json!({
        "type": "set_category", "transaction_ids": [made.rows[1]],
        "category_id": made.groceries,
    });
    let before = snapshot(&app, &token).await;

    for (method, path, data) in every_route(&waiting, &action) {
        let label = format!("{method} {path}");
        let reply = app.api(method, &path, None, data).await;
        let nobody = StatusCode::UNAUTHORIZED;
        assert_eq!(
            reply.status, nobody,
            "no credential {label}: {}",
            reply.body
        );
    }
    let stored = shown(&app, &token, &waiting).await;
    assert_eq!(stored["state"], "pending", "{stored}");
    let one = json!({"enabled": true, "pending": 1});
    assert_eq!(counts(&app, &token).await, one, "nothing proposed");
    assert_eq!(snapshot(&app, &token).await, before, "a refusal wrote");
}

#[tokio::test]
async fn proposals_authz_a_stranger_reaches_no_route_and_another_budgets_proposal_is_not_found() {
    let mut app = TestApp::new().await;
    app.set_proposals(on());
    let (ada, bo, cy) = three_users(&app).await;
    app.uploaded(&bo, HOME).await;
    app.uploaded(&cy, OTHER).await;
    let made = budget(&app, &bo).await;
    let grocer = made.rows[0].as_str();
    let waiting = filing(&app, &bo, &[grocer], &made.groceries).await;
    let action = json!({
        "type": "set_category", "transaction_ids": [made.rows[1]],
        "category_id": made.groceries,
    });

    // Bo's budget is not hers: every route answers as for a budget that does not exist.
    for (method, path, data) in every_route(&waiting, &action) {
        let label = format!("{method} {path}");
        let path = in_budget(&path, HOME);
        let reply = app.api(method, &path, Some(&cy), data).await;
        assert_eq!(reply.status, MISSING, "stranger {label}: {}", reply.body);
        assert!(
            !reply.body.contains("Pelican"),
            "leak {label}: {}",
            reply.body
        );
    }

    // In her own budget his proposal's id names nothing.
    let one = format!("{PROPOSALS}/{waiting}");
    let attempts = [
        (Method::GET, one),
        (Method::POST, approve_path(&waiting)),
        (Method::POST, reject_path(&waiting)),
    ];
    for (method, path) in attempts {
        let label = format!("{method} {path}");
        let path = in_budget(&path, OTHER);
        let reply = app.api(method, &path, Some(&cy), None).await;
        assert_eq!(reply.status, MISSING, "cross {label}: {}", reply.body);
        assert_eq!(code(&reply), "exists", "cross {label}");
    }
    for decision in ["approve", "reject"] {
        let body = Some(decide(&[waiting.as_str(), NO_PROPOSAL], decision));
        let path = in_budget(BULK, OTHER);
        let answer = app.api_ok(Method::POST, &path, &cy, body).await;
        assert_eq!(answer["applied"], 0, "cross bulk {decision}: {answer}");
        let left = json!([
            {"id": waiting, "reason": "not_found"},
            {"id": NO_PROPOSAL, "reason": "not_found"},
        ]);
        assert_eq!(answer["skipped"], left, "cross bulk {decision}");
        assert_eq!(answer["undo"], json!([]), "cross bulk {decision}");
    }
    let empty = json!({"items": [], "next": null});
    let hers = app.api_get(&in_budget(PAGE, OTHER), &cy).await;
    assert_eq!(hers, empty, "her page lists none of his");
    // Cy's budget's log, as an admin reads it, holds none of Bo's entries.
    let hers = app.api_get(&in_budget(ACTIVITY, OTHER), &ada).await;
    assert_eq!(hers, empty, "her activity lists none of his");
    let none = json!({"enabled": true, "pending": 0});
    assert_eq!(app.api_get(&in_budget(COUNTS, OTHER), &cy).await, none);

    // His proposal and his budget are as he left them.
    let stored = shown(&app, &bo, &waiting).await;
    assert_eq!(stored["state"], "pending", "{stored}");
    let now = row(&app, &bo, grocer).await;
    assert_eq!(now["category_id"], Value::Null, "nothing applied");
    let log = app.api_get(&in_budget(ACTIVITY, HOME), &ada).await;
    assert_eq!(log["items"].as_array().unwrap().len(), 1, "{log}");
}

#[tokio::test]
async fn proposals_authz_a_read_only_key_reads_and_neither_proposes_nor_decides() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let waiting = filing(&app, &token, &[made.rows[0].as_str()], &made.groceries).await;
    let reader = app.key(&token, true).await;
    let action = json!({
        "type": "set_category", "transaction_ids": [made.rows[1]],
        "category_id": made.groceries,
    });
    let before = snapshot(&app, &token).await;

    let page = app.api_get(PAGE, &reader).await;
    assert_eq!(page["items"][0]["id"], waiting.as_str(), "a reader lists");
    assert_eq!(shown(&app, &reader, &waiting).await["state"], "pending");
    let one = json!({"enabled": true, "pending": 1});
    assert_eq!(counts(&app, &reader).await, one, "a reader counts");
    let log = app.api_get(ACTIVITY, &reader).await;
    assert_eq!(log["items"][0]["action"], "proposal.created", "{log}");

    for (method, path, data) in writing(&waiting, &action) {
        let label = format!("{method} {path}");
        let refused = app.api_refused(method, &path, &reader, data, DENIED);
        assert_eq!(refused.await, "unauthorized", "read-only {label}");
    }
    assert_eq!(
        counts(&app, &token).await,
        one,
        "nothing proposed or decided"
    );
    assert_eq!(snapshot(&app, &token).await, before, "a refusal wrote");
}

#[tokio::test]
async fn proposals_authz_the_activity_log_answers_an_admin_and_the_admins_keys_only() {
    let mut app = TestApp::new().await;
    app.set_proposals(on());
    let (ada, bo, _cy) = three_users(&app).await;
    app.uploaded(&ada, HOME).await;
    let share = json!({"fileId": HOME, "userId": app.user_id(&bo).await});
    let shared = app.post("/admin/access", Some(&ada), share).await;
    assert_eq!(shared.status, StatusCode::OK, "{}", shared.body);
    let made = budget(&app, &ada).await;
    filing(&app, &ada, &[made.rows[0].as_str()], &made.groceries).await;
    let log = in_budget(ACTIVITY, HOME);

    // An admin reads it signed in, and so does each key the admin minted, a read-only one too.
    let keys = [app.key(&ada, false).await, app.key(&ada, true).await];
    for credential in [ada.as_str(), keys[0].as_str(), keys[1].as_str()] {
        let read = app.api_get(&log, credential).await;
        assert_eq!(read["items"][0]["action"], "proposal.created", "{read}");
    }
    // A member of the budget reads its proposals, but neither the member nor the member's key
    // reads its log.
    let page = app.api_get(&in_budget(PAGE, HOME), &bo).await;
    assert_eq!(page["items"].as_array().unwrap().len(), 1, "{page}");
    let bo_key = app.key(&bo, false).await;
    for credential in [bo.as_str(), bo_key.as_str()] {
        let refused = app.api_refused(Method::GET, &log, credential, None, DENIED);
        assert_eq!(refused.await, "unauthorized", "a member's log");
    }
}

#[tokio::test]
async fn proposals_an_admin_who_is_not_a_member_is_named_on_what_they_did() {
    let mut app = TestApp::new().await;
    app.set_proposals(on());
    let ada = app.sign_in(support::ada()).await;
    app.uploaded(&ada, HOME).await;
    let made = budget(&app, &ada).await;
    // Di is a second admin with no share of Ada's budget.
    let di = json!({"userName": "di", "displayName": "Di", "role": "ADMIN", "enabled": true});
    let created = app.post("/admin/users", Some(&ada), di).await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.body);
    let di = app
        .sign_in(json!({"sub": "99cc", "preferred_username": "di"}))
        .await;

    let by_di = filing(&app, &di, &[made.rows[0].as_str()], &made.groceries).await;
    assert_eq!(shown(&app, &ada, &by_di).await["proposed_by"], "Di");
    let decision = approved(&app, &di, &by_di).await;
    assert_eq!(decision["proposal"]["proposed_by"], "Di");
    assert_eq!(decision["proposal"]["decided_by"], "Di");
    let page = app.api_get(&in_budget(PAGE, HOME), &ada).await;
    assert_eq!(page["items"][0]["decided_by"], "Di", "{page}");
    let log = app.api_get(&in_budget(ACTIVITY, HOME), &ada).await;
    let items = log["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "created and applied: {log}");
    assert!(items.iter().all(|entry| entry["user"] == "Di"), "{log}");
}

#[tokio::test]
async fn proposals_authz_an_api_key_proposes_and_decides_only_when_the_settings_let_keys() {
    let (mut app, token) = started().await;
    let made = budget(&app, &token).await;
    let [first, second, third] = made.rows.each_ref().map(String::as_str);
    let agent = app.key(&token, false).await;
    let key_id = app.api_get("/api-keys", &token).await[0]["id"].to_string();

    // A key proposes, and the proposal says a key did, for the person who minted it.
    let theirs = filing(&app, &agent, &[first], &made.groceries).await;
    let stored = shown(&app, &token, &theirs).await;
    assert_eq!(
        (
            &stored["origin"],
            &stored["origin_ref"],
            &stored["proposed_by"]
        ),
        (&json!("api_key"), &json!(key_id), &json!("Ada Example")),
        "who proposed: {stored}"
    );
    let log = app.api_get(ACTIVITY, &token).await;
    assert_eq!(log["items"][0]["actor"], "api_key", "{log}");
    assert_eq!(log["items"][0]["user"], "Ada Example", "{log}");

    // What it proposed it may not approve, nor anything else: that is a person's.
    let deciding = [
        (approve_path(&theirs), None),
        (reject_path(&theirs), None),
        (BULK.to_owned(), Some(decide(&[theirs.as_str()], "approve"))),
        (BULK.to_owned(), Some(decide(&[theirs.as_str()], "reject"))),
    ];
    for (path, data) in deciding {
        let refused = app.api_refused(Method::POST, &path, &agent, data, DENIED);
        assert_eq!(refused.await, "unauthorized", "a key deciding: {path}");
    }
    let stored = shown(&app, &token, &theirs).await;
    assert_eq!(stored["state"], "pending", "{stored}");
    let now = row(&app, &token, first).await;
    assert_eq!(now["category_id"], Value::Null, "nothing applied");
    // The person signed in approves it.
    let decision = approved(&app, &token, &theirs).await;
    assert_eq!(decision["proposal"]["decided_by"], "Ada Example");

    // With `api_keys_may_approve` the same key decides.
    app.set_proposals(ProposalSettings {
        api_keys_may_approve: true,
        ..on()
    });
    let approving = filing(&app, &agent, &[second], &made.groceries).await;
    let rejecting = filing(&app, &agent, &[third], &made.groceries).await;
    let bulk = filing(&app, &agent, &[third], &made.pets).await;
    let decision = approved(&app, &agent, &approving).await;
    assert_eq!(decision["proposal"]["state"], "applied", "{decision}");
    let now = row(&app, &token, second).await;
    assert_eq!(
        now["category_id"],
        made.groceries.as_str(),
        "applied by key"
    );
    let path = reject_path(&rejecting);
    let decision = app.api_ok(Method::POST, &path, &agent, None).await;
    assert_eq!(decision["proposal"]["state"], "rejected", "{decision}");
    let body = Some(decide(&[bulk.as_str()], "approve"));
    let answer = app.api_ok(Method::POST, BULK, &agent, body).await;
    assert_eq!(
        (&answer["applied"], &answer["pending"]),
        (&json!(1), &json!(0))
    );
    let log = app.api_get(ACTIVITY, &token).await;
    let newest = &log["items"][0];
    assert_eq!(
        (&newest["action"], &newest["actor"]),
        (&json!("proposal.applied"), &json!("api_key")),
        "{newest}"
    );
}

#[tokio::test]
async fn proposals_csrf_a_cookie_post_without_the_request_header_is_refused() {
    let (app, token) = started().await;
    let made = budget(&app, &token).await;
    let grocer = made.rows[0].as_str();
    let bearer = format!("Bearer {token}");
    let trade = [("authorization", bearer.as_str()), MARKER, OWN_ORIGIN];
    let traded = ask(&app, Method::POST, "/session/cookie", &trade, None).await;
    assert_eq!(traded.status, StatusCode::NO_CONTENT, "{}", traded.body);
    let set = traded.headers[SET_COOKIE].to_str().unwrap();
    let cookie = set.split(';').next().unwrap().to_owned();
    let cookie = ("cookie", cookie.as_str());
    let action = json!({
        "type": "set_category", "transaction_ids": [grocer], "category_id": made.groceries,
    });
    let data = json!({"action": action, "note": ""});
    let post = Method::POST;

    // Not the page's own request: no header, the wrong value, another site's origin.
    let forged: [Vec<(&str, &str)>; 4] = [
        vec![cookie],
        vec![cookie, OWN_ORIGIN],
        vec![cookie, ("x-fgbudget-request", "0")],
        vec![cookie, MARKER, ("origin", "https://evil.example.test")],
    ];
    for headers in &forged {
        let reply = ask(&app, post.clone(), PROPOSALS, headers, Some(data.clone())).await;
        assert_eq!(reply.status, DENIED, "forged proposal: {}", reply.body);
        assert_eq!(code(&reply), "unauthorized", "forged proposal");
    }
    let none = json!({"enabled": true, "pending": 0});
    assert_eq!(counts(&app, &token).await, none, "nothing proposed");

    // The page's own request proposes, as a person.
    let own = [cookie, MARKER, OWN_ORIGIN];
    let made_by_page = ask(&app, post.clone(), PROPOSALS, &own, Some(data)).await;
    let created = StatusCode::CREATED;
    assert_eq!(made_by_page.status, created, "{}", made_by_page.body);
    let stored = made_by_page.json()["data"].take();
    assert_eq!(stored["origin"], "person", "{stored}");
    let waiting = id(&stored);

    // A forged approval, rejection or bulk decision decides nothing.
    let decisions = [
        (approve_path(&waiting), None),
        (reject_path(&waiting), None),
        (
            BULK.to_owned(),
            Some(decide(&[waiting.as_str()], "approve")),
        ),
    ];
    for (path, data) in &decisions {
        for headers in &forged {
            let reply = ask(&app, post.clone(), path, headers, data.clone()).await;
            assert_eq!(reply.status, DENIED, "forged {path}: {}", reply.body);
        }
    }
    let stored = shown(&app, &token, &waiting).await;
    assert_eq!(stored["state"], "pending", "{stored}");
    let now = row(&app, &token, grocer).await;
    assert_eq!(now["category_id"], Value::Null, "nothing applied");

    // Reading rides on the cookie alone; the page's own approval applies.
    let page = ask(&app, Method::GET, PAGE, &[cookie], None).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let approval = ask(&app, post, &approve_path(&waiting), &own, None).await;
    assert_eq!(approval.status, StatusCode::OK, "{}", approval.body);
    let decision = approval.json()["data"].take();
    assert_eq!(decision["proposal"]["state"], "applied", "{decision}");
    assert_eq!(decision["proposal"]["decided_by"], "Ada Example");
}
