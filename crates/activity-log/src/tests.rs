use chrono::{Duration, Utc};
use fgbudget_orm::DbConnection;
use fgbudget_orm::user::Role;
use fgbudget_queries::{
    ActivityFilter, NewFile, NewUser, QueryError, insert_file, insert_user, page_activity,
};
use serde_json::{Value, json};

use crate::{Actor, Entry, codes, prune, record};

const HOME: &str = "budget-orchard";
const ALL: ActivityFilter<'static> = ActivityFilter {
    action: None,
    user_id: None,
};

async fn database() -> (tempfile::TempDir, DbConnection, String) {
    let dir = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&dir.path().join("server.db"))
        .await
        .unwrap();
    let owner = NewUser {
        user_name: "invented-owner".to_owned(),
        display_name: None,
        role: Role::Admin,
        enabled: true,
        is_owner: true,
    };
    let owner = insert_user(&db, owner).await.unwrap();
    let file = NewFile {
        id: HOME.to_owned(),
        group_id: "group-orchard".to_owned(),
        sync_version: Some(2),
        name: "Invented".to_owned(),
        owner_id: owner.id.clone(),
    };
    insert_file(&db, file).await.unwrap();
    (dir, db, owner.id)
}

#[tokio::test]
async fn activity_an_entry_is_kept_with_its_actor_subject_and_cleaned_detail() {
    let (_dir, db, owner) = database().await;
    let detail = json!({"kind": "set_category", "affected": 3, "api_key": "never", "inner": {"token": "no", "count": 1}});
    let entry = Entry::new(HOME, Actor::Mcp, codes::PROPOSAL_APPLIED, "proposal-1")
        .by(Some(&owner))
        .with_detail(detail);
    record(&db, entry, Utc::now()).await;

    let listed = page_activity(&db, HOME, ALL, None, 10).await.unwrap();
    assert_eq!(listed.len(), 1);
    let row = &listed[0];
    assert_eq!(
        (
            row.actor.as_str(),
            row.action.as_str(),
            row.subject.as_str()
        ),
        ("mcp", "proposal.applied", "proposal-1")
    );
    assert_eq!(row.user_id.as_deref(), Some(owner.as_str()));
    let stored: Value = serde_json::from_str(row.detail.as_deref().unwrap()).unwrap();
    assert_eq!(
        stored,
        json!({"kind": "set_category", "affected": 3, "inner": {"count": 1}})
    );
}

#[tokio::test]
async fn activity_a_detail_that_is_no_object_is_dropped_and_a_huge_one_is_cut() {
    let (_dir, db, _) = database().await;
    let plain = Entry::new(HOME, Actor::Server, codes::PROPOSAL_FAILED, "proposal-2")
        .with_detail(json!("free text"));
    record(&db, plain, Utc::now()).await;
    let ids: Vec<String> = (0..2000).map(|index| format!("row-{index}")).collect();
    let huge = Entry::new(HOME, Actor::Person, codes::PROPOSAL_CREATED, "proposal-3")
        .with_detail(json!({ "ids": ids }));
    record(&db, huge, Utc::now()).await;

    let listed = page_activity(&db, HOME, ALL, None, 10).await.unwrap();
    assert_eq!(listed[0].detail.as_deref(), Some(r#"{"truncated":true}"#));
    assert_eq!(listed[1].detail, None);
}

#[tokio::test]
async fn activity_pages_run_newest_first_and_old_entries_are_pruned() {
    let (_dir, db, _) = database().await;
    let now = Utc::now();
    for (index, age_days) in [500, 30, 1].into_iter().enumerate() {
        let subject = format!("proposal-{index}");
        let entry = Entry::new(HOME, Actor::Person, codes::PROPOSAL_CREATED, &subject);
        record(&db, entry, now - Duration::days(age_days)).await;
    }
    let first = page_activity(&db, HOME, ALL, None, 2).await.unwrap();
    // One past the limit says another page follows.
    assert_eq!(first.len(), 3);
    assert_eq!(first[0].subject, "proposal-2");
    let rest = page_activity(&db, HOME, ALL, Some(first[1].id), 2)
        .await
        .unwrap();
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].subject, "proposal-0");

    assert_eq!(prune(&db, 400, now).await.unwrap(), 1);
    assert_eq!(
        page_activity(&db, HOME, ALL, None, 10).await.unwrap().len(),
        2
    );
    // An entry that names no budget of the server is not stored, and nothing fails.
    let stray = Entry::new(
        "no-such-budget",
        Actor::Person,
        codes::PROPOSAL_CREATED,
        "x",
    );
    record(&db, stray, now).await;
    assert_eq!(
        page_activity(&db, HOME, ALL, None, 10).await.unwrap().len(),
        2
    );
}

async fn subjects(db: &DbConnection, filter: ActivityFilter<'_>) -> Vec<String> {
    let listed = page_activity(db, HOME, filter, None, 10).await.unwrap();
    listed.into_iter().map(|row| row.subject).collect()
}

#[tokio::test]
async fn activity_a_page_narrows_to_one_action_and_one_user_and_refuses_a_malformed_one() {
    let (_dir, db, owner) = database().await;
    let now = Utc::now();
    let done = [
        (codes::PROPOSAL_CREATED, Some(owner.as_str())),
        (codes::PROPOSAL_APPLIED, Some(owner.as_str())),
        (codes::PROPOSAL_FAILED, None),
    ];
    for (index, (code, user)) in done.into_iter().enumerate() {
        let entry = Entry::new(HOME, Actor::Person, code, &format!("proposal-{index}")).by(user);
        record(&db, entry, now).await;
    }
    let applied = ActivityFilter {
        action: Some(codes::PROPOSAL_APPLIED),
        user_id: None,
    };
    assert_eq!(subjects(&db, applied).await, ["proposal-1"]);
    let theirs = ActivityFilter {
        action: None,
        user_id: Some(&owner),
    };
    assert_eq!(subjects(&db, theirs).await, ["proposal-1", "proposal-0"]);
    let both = ActivityFilter {
        action: Some(codes::PROPOSAL_FAILED),
        user_id: Some(&owner),
    };
    assert!(subjects(&db, both).await.is_empty());
    for bad in [
        ActivityFilter {
            action: Some("two words"),
            user_id: None,
        },
        ActivityFilter {
            action: None,
            user_id: Some("not/an/id"),
        },
    ] {
        let refused = page_activity(&db, HOME, bad, None, 10).await;
        assert!(matches!(refused, Err(QueryError::Invalid(_))), "{bad:?}");
    }
}
