use std::net::IpAddr;

use chrono::{DateTime, Duration, Utc};
use fgbudget_auth::{Identity, Via, admit};
use fgbudget_config::UserCreationMode;
use fgbudget_orm::user::{self, Role};
use fgbudget_orm::{DbConnection, api_key};
use fgbudget_queries::{
    NewApiKey, UserEdit, find_api_key_by_hash, insert_api_key, revoke_api_key, update_user,
};

use crate::verifier::MAX_FAILURES_PER_WINDOW;
use crate::{ApiKeys, KeyRefusal, is_api_key, mint};

const CLIENT: &str = "192.0.2.44";

async fn database() -> (tempfile::TempDir, DbConnection, user::Model) {
    let dir = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&dir.path().join("server.db"))
        .await
        .unwrap();
    let identity = Identity {
        user_name: "ada".to_owned(),
        name: None,
        email: None,
    };
    let user = admit(&db, UserCreationMode::Manual, identity).await;
    (dir, db, user.unwrap().unwrap())
}

/// Mints and stores a read-only key; returns the key itself and its row.
async fn stored(db: &DbConnection, user: &user::Model) -> (String, api_key::Model) {
    let minted = mint().unwrap();
    let key = NewApiKey {
        user_id: user.id.clone(),
        name: "agent".into(),
        key_hash: minted.hash,
        prefix: minted.prefix,
        read_only: true,
    };
    let row = insert_api_key(db, key, Utc::now()).await.unwrap().unwrap();
    (minted.secret, row)
}

fn client(address: &str) -> IpAddr {
    address.parse().unwrap()
}

#[test]
fn a_minted_key_is_the_prefix_and_64_hex_digits_and_only_its_start_is_kept() {
    let minted = mint().unwrap();
    let digits = minted.secret.strip_prefix("fgb_").unwrap();
    assert_eq!(digits.len(), 64);
    assert!(digits.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(minted.prefix, &minted.secret[..12]);
    assert_eq!(minted.hash.len(), 64);
    assert!(!minted.secret.contains(&minted.hash));
    assert_ne!(mint().unwrap().secret, minted.secret);
    assert!(is_api_key(&minted.secret));
    assert!(!is_api_key(&"0".repeat(64)));
}

#[tokio::test]
async fn only_a_stored_unrevoked_key_of_an_enabled_user_is_verified() {
    let (_dir, db, user) = database().await;
    let keys = ApiKeys::new(db.clone());
    let now = Utc::now();
    let (secret, row) = stored(&db, &user).await;
    let actor = keys.verify(&secret, client(CLIENT), now).await.unwrap();
    assert_eq!(
        (actor.user_id.as_str(), actor.role),
        (user.id.as_str(), Role::Admin)
    );
    let via = Via::ApiKey {
        id: row.id,
        read_only: true,
    };
    assert_eq!(actor.via, via);
    assert!(actor.is_read_only() && !actor.is_session());

    let malformed = [
        mint().unwrap().secret,
        secret.to_uppercase(),
        secret[..secret.len() - 1].to_owned(),
        format!("{secret}0"),
        "fgb_".to_owned(),
        row.key_hash.clone(),
        format!("fgb_{}", row.key_hash),
    ];
    for presented in malformed {
        let refused = keys.verify(&presented, client(CLIENT), now).await;
        assert!(matches!(refused, Err(KeyRefusal::Unknown)), "{presented}");
    }

    // Another user cannot revoke the key; its own user can, once.
    assert!(
        !revoke_api_key(&db, "someone-else", row.id, now)
            .await
            .unwrap()
    );
    assert!(revoke_api_key(&db, &user.id, row.id, now).await.unwrap());
    assert!(!revoke_api_key(&db, &user.id, row.id, now).await.unwrap());
    let revoked = keys.verify(&secret, client(CLIENT), now).await;
    assert!(matches!(revoked, Err(KeyRefusal::Revoked)));

    let (secret, _row) = stored(&db, &user).await;
    let edit = UserEdit {
        id: user.id,
        user_name: user.user_name,
        display_name: None,
        role: Role::Admin,
        enabled: false,
    };
    update_user(&db, edit).await.unwrap().unwrap();
    let disabled = keys.verify(&secret, client(CLIENT), now).await;
    assert!(matches!(disabled, Err(KeyRefusal::Unknown)));
}

#[tokio::test]
async fn a_key_in_use_is_marked_at_most_once_a_minute() {
    let (_dir, db, user) = database().await;
    let keys = ApiKeys::new(db.clone());
    let (secret, row) = stored(&db, &user).await;
    assert_eq!(row.last_used_at, None);
    // Whole seconds, so the stored time reads back equal whatever the column keeps of the rest.
    let start = DateTime::from_timestamp(Utc::now().timestamp(), 0).unwrap();
    for (at, expected) in [(0, 0), (59, 0), (60, 60)] {
        let now = start + Duration::seconds(at);
        keys.verify(&secret, client(CLIENT), now).await.unwrap();
        let (seen, _) = find_api_key_by_hash(&db, &row.key_hash)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(seen.last_used_at, Some(start + Duration::seconds(expected)));
    }
}

#[tokio::test]
async fn failures_past_the_budget_are_too_many_and_never_cost_a_valid_key() {
    let (_dir, db, user) = database().await;
    let keys = ApiKeys::new(db.clone());
    let now = Utc::now();
    let (secret, _row) = stored(&db, &user).await;
    let wrong = mint().unwrap().secret;
    for attempt in 1..=MAX_FAILURES_PER_WINDOW {
        let refused = keys.verify(&wrong, client(CLIENT), now).await;
        assert!(
            matches!(refused, Err(KeyRefusal::Unknown)),
            "attempt {attempt}"
        );
    }
    let over = keys.verify(&wrong, client(CLIENT), now).await;
    assert!(matches!(over, Err(KeyRefusal::TooManyFailures)));
    assert!(keys.verify(&secret, client(CLIENT), now).await.is_ok());
    let elsewhere = keys.verify(&wrong, client("192.0.2.45"), now).await;
    assert!(matches!(elsewhere, Err(KeyRefusal::Unknown)));
    let next_minute = now + Duration::seconds(60);
    let again = keys.verify(&wrong, client(CLIENT), next_minute).await;
    assert!(matches!(again, Err(KeyRefusal::Unknown)));
}
