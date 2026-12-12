//! fgbudget's own API through the real router: who is asking, which budget a request means,
//! who may reach it and what a read-only key may do.

use crate::support::api::{HOME, household, keys};
use crate::support::{PUBLIC_URL, TestApp, ada, three_users};
use axum::http::header::LOCATION;
use axum::http::{Method, StatusCode};
use fgbudget_extractors::{Access, ScopeSettings};
use fgbudget_queries::grant_file_access;
use fgbudget_route_table::Protocol;
use fgbudget_router::routes;
use serde_json::{Value, json};
use url::Url;

const SECOND: &str = "4f0c2a9e-7b1d-4c3a-9e5f-0a1b2c3d4e11";

fn scope(default_budget: &str) -> ScopeSettings {
    ScopeSettings {
        default_budget: Some(default_budget.to_owned()),
        ..ScopeSettings::default()
    }
}

#[tokio::test]
async fn session_describes_the_actor_and_the_budgets_they_may_open() {
    let app = TestApp::new().await;
    let token = app.sign_in(ada()).await;
    let empty = app.api_get("/session", &token).await;
    assert_eq!(
        keys(&empty),
        [
            "budget",
            "budgets",
            "can_manage_api_keys",
            "can_write",
            "role",
            "user"
        ]
    );
    assert_eq!(keys(&empty["user"]), ["display_name", "id"]);
    assert_eq!(empty["user"]["display_name"], "Ada Example");
    assert_eq!(empty["user"]["id"], app.user_id(&token).await);
    assert_eq!(empty["role"], "admin");
    assert_eq!(empty["can_write"], true);
    assert_eq!(empty["can_manage_api_keys"], true);
    assert!(empty["budget"].is_null());
    assert_eq!(empty["budgets"], json!([]));

    app.uploaded(&token, HOME).await;
    let session = app.api_get("/session", &token).await;
    assert_eq!(session["budget"], json!({"id": HOME, "name": "Household"}));
    let budgets = app.api_get("/budgets", &token).await;
    assert_eq!(budgets, session["budgets"]);
    let budget = &budgets[0];
    assert_eq!(
        keys(budget),
        ["can_manage", "id", "is_default", "name", "owner"]
    );
    assert_eq!(budget["id"], HOME);
    assert_eq!(budget["is_default"], true);
    assert_eq!(budget["owner"], session["user"]);

    // A read-only key is the same person, told it cannot write.
    let key = app.key(&token, true).await;
    let session = app.api_get("/session", &key).await;
    assert_eq!(session["can_write"], false);
    assert_eq!(session["user"]["display_name"], "Ada Example");
    assert_eq!(session["can_manage_api_keys"], false);
    let writable = app.key(&token, false).await;
    let session = app.api_get("/session", &writable).await;
    assert_eq!(session["can_write"], true);
    assert_eq!(session["can_manage_api_keys"], false);
}

#[tokio::test]
async fn a_request_without_a_credential_is_unauthenticated() {
    let app = TestApp::new().await;
    for path in ["/session", "/budgets", "/accounts", "/members"] {
        let reply = app.api(Method::GET, path, None, None).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{path}");
        let errors = reply.json()["errors"].take();
        let first = errors.as_object().unwrap().values().next().unwrap().clone();
        assert_eq!(first[0]["code"], "unauthenticated", "{path}");
    }
}

#[tokio::test]
async fn web_sign_in_is_the_openid_flow_and_sign_out_ends_the_session() {
    let app = TestApp::new().await;
    let reply = app.api(Method::POST, "/sign-in", None, None).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(reply.headers["cache-control"], "no-store");
    let data = reply.json()["data"].take();
    assert_eq!(keys(&data), ["authorization_url"]);
    let authorization = Url::parse(data["authorization_url"].as_str().unwrap()).unwrap();

    // The browser comes back to this origin, where the UI picks the token up.
    let landed = app.finish_login(&authorization, ada()).await;
    assert_eq!(landed.status, StatusCode::FOUND, "{}", landed.body);
    let location = landed.headers[LOCATION].to_str().unwrap();
    let prefix = format!("{PUBLIC_URL}/openid-cb?token=");
    let token = location.strip_prefix(&prefix).unwrap();
    assert_eq!(
        app.api_get("/session", token).await["user"]["display_name"],
        "Ada Example"
    );

    // A key has no session to end, and ending one does not touch another.
    let other = app.sign_in(ada()).await;
    let key = app.key(&other, false).await;
    let refused = app
        .api_refused(Method::POST, "/sign-out", &key, None, StatusCode::FORBIDDEN)
        .await;
    assert_eq!(refused, "unauthorized");

    let out = app.api_ok(Method::POST, "/sign-out", token, None).await;
    assert!(out.is_null());
    let after = app.api(Method::GET, "/session", Some(token), None).await;
    assert_eq!(after.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.api_get("/session", &other).await["role"], "admin");
}

#[tokio::test]
async fn a_request_that_names_no_budget_gets_the_default_or_is_asked_for_one() {
    let mut app = TestApp::new().await;
    let (_ada, bo, cy) = three_users(&app).await;
    let get = Method::GET;
    let conflict = StatusCode::CONFLICT;

    // No budget at all.
    let none = app.api_refused(get.clone(), "/accounts", &bo, None, conflict);
    assert_eq!(none.await, "budget-required");

    // Exactly one: that one.
    app.uploaded(&bo, HOME).await;
    assert_eq!(app.api_get("/accounts", &bo).await, json!([]));
    assert_eq!(app.api_get("/session", &bo).await["budget"]["id"], HOME);

    // Two and no configured default: the request has to say.
    app.uploaded(&bo, SECOND).await;
    let two = app.api_refused(get.clone(), "/accounts", &bo, None, conflict);
    assert_eq!(two.await, "budget-required");
    assert!(app.api_get("/session", &bo).await["budget"].is_null());
    let named = format!("/accounts?budget={SECOND}");
    assert_eq!(app.api_get(&named, &bo).await, json!([]));

    // The configured default, for those who may open it and nobody else.
    app.set_scope(scope(SECOND));
    assert_eq!(app.api_get("/accounts", &bo).await, json!([]));
    let session = app.api_get("/session", &bo).await;
    assert_eq!(session["budget"]["id"], SECOND);
    let marked: Vec<&Value> = session["budgets"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|budget| budget["is_default"] == true)
        .collect();
    assert_eq!(marked.len(), 1);
    assert_eq!(marked[0]["id"], SECOND);
    let stranger = app.api_refused(get, "/accounts", &cy, None, conflict);
    assert_eq!(stranger.await, "budget-required");
}

#[tokio::test]
async fn a_budget_opens_for_those_it_belongs_to_and_does_not_exist_for_a_stranger() {
    let app = TestApp::new().await;
    let (ada, bo, cy) = three_users(&app).await;
    app.uploaded(&bo, HOME).await;
    let named = format!("/accounts?budget={HOME}");
    let get = Method::GET;

    let not_found = StatusCode::NOT_FOUND;
    let stranger = app.api_refused(get.clone(), &named, &cy, None, not_found);
    assert_eq!(stranger.await, "exists");
    let unknown = format!("/accounts?budget={SECOND}");
    let missing = app.api_refused(get.clone(), &unknown, &bo, None, not_found);
    assert_eq!(missing.await, "exists");
    let malformed = "/accounts?budget=..%2Fserver.db";
    let bad = StatusCode::BAD_REQUEST;
    app.api_refused(get.clone(), malformed, &bo, None, bad)
        .await;
    let twice = format!("/accounts?budget={HOME}&budget={HOME}");
    app.api_refused(get.clone(), &twice, &bo, None, bad).await;
    // A write is refused the same way, before anything is read.
    let payee = Some(json!({"name": "Lantern Cafe"}));
    let path = format!("/payees?budget={HOME}");
    let write = app.api_refused(Method::POST, &path, &cy, payee, not_found);
    assert_eq!(write.await, "exists");

    // An admin opens any budget; a person it was shared with opens it too.
    assert_eq!(app.api_get(&named, &ada).await, json!([]));
    let cy_id = app.user_id(&cy).await;
    grant_file_access(&app.db, HOME, &cy_id).await.unwrap();
    assert_eq!(app.api_get(&named, &cy).await, json!([]));
    assert_eq!(app.api_get("/accounts", &cy).await, json!([]));
}

#[tokio::test]
async fn can_manage_is_true_for_the_owner_and_an_admin_and_false_for_a_member() {
    let app = TestApp::new().await;
    let (ada, bo, cy) = three_users(&app).await;
    app.uploaded(&bo, HOME).await;
    let (bo_id, cy_id) = (app.user_id(&bo).await, app.user_id(&cy).await);
    grant_file_access(&app.db, HOME, &cy_id).await.unwrap();

    for (who, token, can_manage) in [
        ("owner", &bo, true),
        ("member", &cy, false),
        ("admin", &ada, true),
    ] {
        let wanted = json!([{
            "id": HOME,
            "name": "Household",
            "owner": { "id": bo_id, "display_name": "Bo" },
            "is_default": true,
            "can_manage": can_manage
        }]);
        assert_eq!(app.api_get("/budgets", token).await, wanted, "{who}");
        let session = app.api_get("/session", token).await;
        assert_eq!(session["budgets"], wanted, "{who}");
    }
}

#[tokio::test]
async fn a_read_only_key_reads_allowed_routes_and_writes_none() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let key = app.key(&token, true).await;
    let mut reads = 0;
    let mut writes = 0;
    for route in routes() {
        let (Protocol::Api, Some(access)) = (route.protocol, route.access) else {
            continue;
        };
        let path = route
            .path
            .replace("{month}", "2026-11")
            .replace("{category_id}", "nothing")
            .replace("{api_key}", "1")
            .replace("{id}", "nothing");
        let label = format!("{} {path}", route.method);
        let reply = app.api(route.method, &path, Some(&key), None).await;
        match access {
            Access::Read if matches!(route.path, "/mcp/grants" | "/server-config") => {
                assert_eq!(reply.status, StatusCode::FORBIDDEN, "{label}");
            }
            // A question changes no budget, so the key may ask it; without a body or with
            // the model off it is refused for that, never for the key.
            Access::Ask => {
                let refused = [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN];
                assert!(!refused.contains(&reply.status), "{label}: {}", reply.body);
            }
            Access::Read => {
                reads += 1;
                let refused = [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN];
                assert!(!refused.contains(&reply.status), "{label}: {}", reply.body);
            }
            Access::Write => {
                writes += 1;
                assert_eq!(reply.status, StatusCode::FORBIDDEN, "{label}");
                let errors = reply.json()["errors"].take();
                let first = errors.as_object().unwrap().values().next().unwrap().clone();
                assert_eq!(first[0]["code"], "unauthorized", "{label}");
            }
        }
    }
    // Every resource of this API was walked, not a table someone emptied.
    assert!(
        reads >= 11 && writes >= 30,
        "{reads} reads, {writes} writes"
    );
}

#[tokio::test]
async fn members_are_the_owner_and_the_people_a_budget_is_shared_with() {
    let app = TestApp::new().await;
    let (ada, bo, cy) = three_users(&app).await;
    app.uploaded(&bo, HOME).await;
    let (bo_id, cy_id) = (app.user_id(&bo).await, app.user_id(&cy).await);
    grant_file_access(&app.db, HOME, &cy_id).await.unwrap();

    let members = app.api_get("/members", &cy).await;
    let expected = json!([
        {"user_id": bo_id, "display_name": "Bo", "role": "owner", "is_you": false},
        {"user_id": cy_id, "display_name": "Cy", "role": "member", "is_you": true},
    ]);
    assert_eq!(members, expected);
    assert_eq!(
        keys(&members[0]),
        ["display_name", "is_you", "role", "user_id"]
    );
    // An admin who opens it is not thereby a member.
    let named = format!("/members?budget={HOME}");
    let seen = app.api_get(&named, &ada).await;
    assert!(
        seen.as_array()
            .unwrap()
            .iter()
            .all(|member| member["is_you"] == false)
    );
}

#[tokio::test]
async fn about_names_the_version_and_a_body_must_be_the_envelope() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let about = app.api_get("/about", &token).await;
    assert_eq!(
        keys(&about),
        ["dev_mode", "features", "locale", "version", "views"]
    );

    // The envelope is required and unknown fields are refused, as API.md says.
    let extra = json!({"name": "Lantern Cafe", "color": "red"});
    let bad = StatusCode::BAD_REQUEST;
    let post = Method::POST;
    let refused = app.api_refused(post.clone(), "/payees", &token, Some(extra), bad);
    assert_eq!(refused.await, "parsing");
    let bare = axum::http::Request::post("/api/v1/payees")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(axum::body::Body::from(r#"{"name":"Lantern Cafe"}"#));
    assert_eq!(app.send(bare.unwrap()).await.status, bad);
    assert_eq!(app.api_get("/payees", &token).await, json!([]));
    // An unknown path under the prefix answers in the envelope too.
    let unknown = app.api_refused(
        Method::GET,
        "/nothing-here",
        &token,
        None,
        StatusCode::NOT_FOUND,
    );
    assert_eq!(unknown.await, "exists");
}
