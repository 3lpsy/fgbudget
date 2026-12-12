use std::net::IpAddr;

use chrono::{DateTime, Duration, Utc};
use fgbudget_config::{TokenExpiration, UserCreationMode};
use fgbudget_orm::DbConnection;
use fgbudget_orm::user::Role;
use fgbudget_queries::{UserEdit, update_user};

use crate::{
    Actor, FailureLimiter, Identity, PENDING_SECONDS, PublicUrl, SessionRefusal, Sessions, Via,
    admit, begin_sign_in, take_sign_in,
};

async fn database() -> (tempfile::TempDir, DbConnection) {
    let dir = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&dir.path().join("server.db"))
        .await
        .unwrap();
    (dir, db)
}

fn identity(user_name: &str) -> Identity {
    Identity {
        user_name: user_name.to_owned(),
        name: None,
        email: None,
    }
}

/// Whole seconds, so a stored time reads back equal whatever the column keeps of the rest.
fn now() -> DateTime<Utc> {
    DateTime::from_timestamp(Utc::now().timestamp(), 0).unwrap()
}

#[tokio::test]
async fn the_first_sign_in_is_the_owner_and_later_ones_follow_the_mode() {
    let (_dir, db) = database().await;
    let manual = UserCreationMode::Manual;
    let named = Identity {
        name: Some("Ada Example".to_owned()),
        email: Some("ada@example.test".to_owned()),
        ..identity("ada")
    };
    let owner = admit(&db, manual, named).await.unwrap().unwrap();
    assert_eq!((owner.role, owner.is_owner), (Role::Admin, true));
    assert_eq!(owner.display_name.as_deref(), Some("Ada Example"));

    // Manual: an identity no admin created is refused; the owner signs in again as herself.
    assert_eq!(admit(&db, manual, identity("bo")).await.unwrap(), None);
    let again = admit(&db, manual, identity("ada")).await.unwrap().unwrap();
    assert_eq!(again.id, owner.id);

    let bo = admit(&db, UserCreationMode::Login, identity("bo")).await;
    let bo = bo.unwrap().unwrap();
    assert_eq!((bo.role, bo.is_owner), (Role::Basic, false));
    assert_eq!(bo.display_name.as_deref(), Some("bo"));

    // A disabled user is refused in either mode.
    let edit = UserEdit {
        id: bo.id,
        user_name: bo.user_name,
        display_name: None,
        role: Role::Basic,
        enabled: false,
    };
    update_user(&db, edit).await.unwrap().unwrap();
    let disabled = admit(&db, UserCreationMode::Login, identity("bo")).await;
    assert_eq!(disabled.unwrap(), None);
}

#[tokio::test]
async fn a_session_ends_by_the_configured_policy_and_with_its_user() {
    let (_dir, db) = database().await;
    let user = admit(&db, UserCreationMode::Manual, identity("ada")).await;
    let user = user.unwrap().unwrap();
    let start = now();
    let provider_end = Some(start + Duration::seconds(90));

    let never = Sessions::new(db.clone(), TokenExpiration::Never);
    assert_eq!(never.expires_at(provider_end, start), None);
    let provider = Sessions::new(db.clone(), TokenExpiration::OpenidProvider);
    assert_eq!(provider.expires_at(provider_end, start), provider_end);
    assert_eq!(provider.expires_at(None, start), None);

    let timed = Sessions::new(db.clone(), TokenExpiration::Seconds(60));
    let token = timed.create(&user.id, provider_end, start).await.unwrap();
    assert_eq!(token.len(), 64);
    let almost = start + Duration::seconds(59);
    assert_eq!(timed.find(&token, almost).await.unwrap().user_id, user.id);
    // The end itself is already past it.
    let at_end = timed.find(&token, start + Duration::seconds(60)).await;
    assert!(matches!(at_end, Err(SessionRefusal::Expired)));
    let unknown = timed.find("not-a-token", start).await;
    assert!(matches!(unknown, Err(SessionRefusal::NotFound)));

    // Disabling the user ends the session: it reads as no session at all.
    let edit = UserEdit {
        id: user.id.clone(),
        user_name: user.user_name.clone(),
        display_name: None,
        role: Role::Admin,
        enabled: false,
    };
    update_user(&db, edit).await.unwrap().unwrap();
    let disabled = timed.find(&token, start).await;
    assert!(matches!(disabled, Err(SessionRefusal::NotFound)));
}

#[tokio::test]
async fn a_pending_sign_in_is_taken_once_and_only_before_its_end() {
    let (_dir, db) = database().await;
    let start = now();
    let return_url = "https://budget.example.test";
    let first = begin_sign_in(&db, return_url, start).await.unwrap();
    assert_ne!(first.state, first.code_verifier);
    let taken = take_sign_in(&db, &first.state, start).await.unwrap();
    assert_eq!(taken, Some(first.clone()));
    assert_eq!(take_sign_in(&db, &first.state, start).await.unwrap(), None);

    let late = begin_sign_in(&db, return_url, start).await.unwrap();
    let end = start + Duration::seconds(PENDING_SECONDS);
    assert_eq!(take_sign_in(&db, &late.state, end).await.unwrap(), None);
}

#[test]
fn a_sign_in_returns_only_to_this_server_or_localhost() {
    let public = PublicUrl::parse("https://budget.example.test").unwrap();
    assert_eq!(
        public.callback(),
        "https://budget.example.test/openid/callback"
    );
    for valid in [
        "https://budget.example.test",
        "http://budget.example.test:8080/app",
        "http://localhost:5173",
        "actual://localhost/openid",
    ] {
        assert!(public.is_valid_return_url(valid), "{valid}");
    }
    for invalid in [
        "",
        "budget.example.test",
        "https://evil.example.test",
        "https://budget.example.test.evil.example.test",
        "https://evil.example.test/?budget.example.test",
        "javascript:alert(1)",
        "actual://openid-cb",
        "http://127.0.0.1:5173",
    ] {
        assert!(!public.is_valid_return_url(invalid), "{invalid}");
    }
    assert!(PublicUrl::parse("not a url").is_err());
    assert!(public.is_https());
    let plain = PublicUrl::parse("http://budget.example.test:8080").unwrap();
    assert!(!plain.is_https());
    assert_eq!(plain.origin(), "http://budget.example.test:8080");
}

#[test]
fn only_failures_past_the_budget_are_limited_and_only_for_their_window() {
    let limiter = FailureLimiter::sign_in();
    let client: IpAddr = "192.0.2.44".parse().unwrap();
    for _ in 0..4 {
        limiter.record(client, 1000);
    }
    assert!(!limiter.is_limited(client, 1000));
    assert_eq!(limiter.record(client, 1000), 5);
    assert!(limiter.is_limited(client, 1000));
    // The same address seen through a dual-stack socket shares the count; another does not.
    assert!(limiter.is_limited("::ffff:192.0.2.44".parse().unwrap(), 1000));
    assert!(!limiter.is_limited("192.0.2.45".parse().unwrap(), 1000));
    assert!(!limiter.is_limited(client, 1000 + 15 * 60));
}

#[tokio::test]
async fn an_email_shaped_user_name_is_stored_and_matched_exactly() {
    use fgbudget_queries::{NewUser, count_users, insert_user};

    let (_dir, db) = database().await;
    let manual = UserCreationMode::Manual;
    admit(&db, manual, identity("owner@example.test"))
        .await
        .unwrap()
        .unwrap();
    // As a declared budget or an admin creates the account, before its first sign-in.
    let declared = NewUser {
        user_name: "ada.l@example.test".to_owned(),
        display_name: None,
        role: Role::Basic,
        enabled: true,
        is_owner: false,
    };
    let ada = insert_user(&db, declared).await.unwrap();
    let signed_in = admit(&db, manual, identity("ada.l@example.test")).await;
    assert_eq!(signed_in.unwrap().unwrap().id, ada.id);

    // Another case, the bare local part, a trailing dot or a look-alike is nobody.
    for other in [
        "Ada.L@example.test",
        "ada.l",
        "ada.l@example.test.",
        "ada_l@example.test",
    ] {
        let refused = admit(&db, manual, identity(other)).await.unwrap();
        assert_eq!(refused, None, "{other}");
    }
    assert_eq!(count_users(&db).await.unwrap(), 2);
}

fn via(via: Via) -> Actor {
    Actor {
        user_id: "u1".into(),
        user_name: "ada".into(),
        display_name: None,
        role: Role::Basic,
        via,
    }
}

fn grant(may_write: bool, may_propose: bool) -> Actor {
    via(Via::McpGrant {
        grant_id: "g1".into(),
        may_write,
        budget_writes: may_write,
        may_propose,
    })
}

#[test]
fn a_propose_grant_files_proposals_and_never_writes() {
    let propose = grant(false, true);
    assert!(propose.is_proposer());
    assert!(propose.is_read_only());
    assert!(!propose.is_mcp_writer() && !propose.is_mcp_budget_manager());
    assert!(!grant(false, false).is_proposer());
    assert!(grant(true, false).is_proposer());
    let key = |read_only| via(Via::ApiKey { id: 1, read_only });
    assert!(!key(true).is_proposer() && key(false).is_proposer());
}
