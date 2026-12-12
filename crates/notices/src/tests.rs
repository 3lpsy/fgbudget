use chrono::{Duration, Utc};
use fgbudget_orm::user::Role;
use fgbudget_orm::{DbConnection, notice};
use fgbudget_queries::{
    NewFile, NewNotice, NewUser, NoticeFilter, NoticeScope, count_unread_notices, dismiss_notice,
    insert_file, insert_user, list_notices, mark_notice_read, report_notice,
};
use fgbudget_wire_meta::Pagination;
use serde_json::{Value, json};

use crate::{Notice, Retention, Severity, Source, codes, prune, try_report};

const KITCHEN: &str = "budget-kitchen";
const WORKSHOP: &str = "budget-workshop";

/// A fresh server database with one owner and two budget files.
async fn database() -> (tempfile::TempDir, DbConnection) {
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
    for id in [KITCHEN, WORKSHOP] {
        let file = NewFile {
            id: id.to_owned(),
            group_id: format!("group-{id}"),
            sync_version: Some(2),
            name: "Invented".to_owned(),
            owner_id: owner.id.clone(),
        };
        insert_file(&db, file).await.unwrap();
    }
    (dir, db)
}

fn page() -> Pagination {
    Pagination { page: 0, size: 50 }
}

async fn feed(db: &DbConnection, scope: &NoticeScope) -> Vec<notice::Model> {
    let (notices, total) = list_notices(db, scope, &NoticeFilter::default(), &page())
        .await
        .unwrap();
    assert_eq!(total as usize, notices.len());
    notices
}

fn bank_failure(file_id: &str) -> Notice {
    Notice::error(
        Source::BankSync,
        codes::BANK_SYNC_FAILED,
        "The bank did not answer",
    )
    .for_budget(file_id)
}

fn kitchen() -> NoticeScope {
    NoticeScope::Files(vec![KITCHEN.to_owned()])
}

#[tokio::test]
async fn notices_coalescing_a_repeating_failure_updates_one_row() {
    let (_dir, db) = database().await;
    let first = try_report(&db, bank_failure(KITCHEN)).await.unwrap();
    let again = try_report(
        &db,
        bank_failure(KITCHEN).with_detail(json!({ "attempt": 2 })),
    )
    .await
    .unwrap();
    assert_eq!(again.id, first.id);
    assert_eq!((first.count, again.count), (1, 2));
    assert!(again.last_seen_at >= first.last_seen_at);
    assert_eq!(again.detail.as_deref(), Some(r#"{"attempt":2}"#));

    // Another budget, another code and the server itself are each their own notice.
    try_report(&db, bank_failure(WORKSHOP)).await.unwrap();
    let other = Notice::warning(Source::Sync, codes::LIVE_COPY_REBUILT, "Rebuilt");
    try_report(&db, other.clone().for_budget(KITCHEN))
        .await
        .unwrap();
    try_report(&db, other.clone()).await.unwrap();
    try_report(&db, other).await.unwrap();
    assert_eq!(feed(&db, &NoticeScope::All).await.len(), 4);

    // A dismissed notice is finished: the same failure afterwards starts a new one.
    assert!(
        dismiss_notice(&db, &NoticeScope::All, first.id, Utc::now())
            .await
            .unwrap()
    );
    let fresh = try_report(&db, bank_failure(KITCHEN)).await.unwrap();
    assert_ne!(fresh.id, first.id);
    assert_eq!(fresh.count, 1);
}

#[tokio::test]
async fn notices_scoping_a_member_sees_their_budgets_and_none_of_the_servers_own() {
    let (_dir, db) = database().await;
    let mine = try_report(&db, bank_failure(KITCHEN)).await.unwrap();
    let theirs = try_report(&db, bank_failure(WORKSHOP)).await.unwrap();
    let global = Notice::error(
        Source::Worker,
        codes::WORKER_PASS_FAILED,
        "The worker stopped",
    );
    let global = try_report(&db, global).await.unwrap();

    let seen: Vec<i64> = feed(&db, &kitchen()).await.iter().map(|n| n.id).collect();
    assert_eq!(seen, [mine.id]);
    assert!(feed(&db, &NoticeScope::Files(Vec::new())).await.is_empty());
    assert_eq!(feed(&db, &NoticeScope::All).await.len(), 3);
    assert_eq!(count_unread_notices(&db, &kitchen()).await.unwrap(), 1);
    assert_eq!(
        count_unread_notices(&db, &NoticeScope::All).await.unwrap(),
        3
    );

    // Out of scope is not found, for reading and for dismissing, and nothing changes.
    let now = Utc::now();
    for id in [theirs.id, global.id] {
        assert!(!mark_notice_read(&db, &kitchen(), id, now).await.unwrap());
        assert!(!dismiss_notice(&db, &kitchen(), id, now).await.unwrap());
    }
    assert_eq!(
        count_unread_notices(&db, &NoticeScope::All).await.unwrap(),
        3
    );

    assert!(
        mark_notice_read(&db, &kitchen(), mine.id, now)
            .await
            .unwrap()
    );
    assert_eq!(count_unread_notices(&db, &kitchen()).await.unwrap(), 0);
    let unread = NoticeFilter {
        is_unread_only: true,
        ..NoticeFilter::default()
    };
    let (left, _) = list_notices(&db, &NoticeScope::All, &unread, &page())
        .await
        .unwrap();
    assert_eq!(left.len(), 2);
    let errors = NoticeFilter {
        severity: Some("error".to_owned()),
        source: Some("worker".to_owned()),
        ..NoticeFilter::default()
    };
    let (found, _) = list_notices(&db, &NoticeScope::All, &errors, &page())
        .await
        .unwrap();
    assert_eq!(found.iter().map(|n| n.id).collect::<Vec<_>>(), [global.id]);
    let bad = NoticeFilter {
        severity: Some("fatal".to_owned()),
        ..NoticeFilter::default()
    };
    assert!(
        list_notices(&db, &NoticeScope::All, &bad, &page())
            .await
            .is_err()
    );

    assert!(dismiss_notice(&db, &kitchen(), mine.id, now).await.unwrap());
    assert!(feed(&db, &kitchen()).await.is_empty());
    assert!(
        !mark_notice_read(&db, &kitchen(), mine.id, now)
            .await
            .unwrap()
    );
}

/// A stored notice last seen `days` ago.
async fn aged(db: &DbConnection, code: &str, days: i64) -> notice::Model {
    let new = NewNotice {
        severity: "warning".to_owned(),
        source: "worker".to_owned(),
        code: code.to_owned(),
        message: "Invented".to_owned(),
        file_id: None,
        detail: None,
    };
    report_notice(db, new, Utc::now() - Duration::days(days))
        .await
        .unwrap()
}

#[tokio::test]
async fn notices_retention_drops_the_old_and_the_surplus() {
    let (_dir, db) = database().await;
    let old = aged(&db, "old", 40).await;
    let mut recent = Vec::new();
    for (code, days) in [("a", 5), ("b", 4), ("c", 3), ("d", 2)] {
        recent.push(aged(&db, code, days).await.id);
    }
    let retention = Retention {
        max_age_days: 30,
        max_count: 3,
    };
    assert_eq!(prune(&db, retention, Utc::now()).await.unwrap(), 2);
    let kept: Vec<i64> = feed(&db, &NoticeScope::All)
        .await
        .iter()
        .map(|n| n.id)
        .collect();
    assert!(!kept.contains(&old.id));
    // Newest first: the three most recently seen stay.
    assert_eq!(kept, [recent[3], recent[2], recent[1]]);
    assert_eq!(prune(&db, retention, Utc::now()).await.unwrap(), 0);
}

#[tokio::test]
async fn notices_keep_no_credential_and_no_unreadable_text() {
    let (_dir, db) = database().await;
    let detail = json!({
        "status": 502,
        "access_url": "https://user:hunter2@bridge.example.com",
        "nested": { "api_key": "fgb_invented", "tries": [ { "token": "t0k", "n": 1 } ] },
    });
    let noisy = Notice::new(
        Severity::Warning,
        Source::Worker,
        codes::MAIL_INTAKE_FAILED,
        format!("line one\nline two{}", "x".repeat(600)),
    )
    .with_detail(detail);
    let stored = try_report(&db, noisy).await.unwrap();
    assert_eq!(stored.message.chars().count(), 500);
    assert!(!stored.message.contains('\n'));
    let kept: Value = serde_json::from_str(stored.detail.as_deref().unwrap()).unwrap();
    assert_eq!(
        kept,
        json!({ "status": 502, "nested": { "tries": [ { "n": 1 } ] } })
    );

    let huge = Notice::info(Source::Worker, codes::WORKER_PASS_FAILED, " ")
        .with_detail(json!({ "text": "y".repeat(9_000) }));
    let stored = try_report(&db, huge).await.unwrap();
    assert_eq!(stored.message, codes::WORKER_PASS_FAILED);
    assert_eq!(stored.detail.as_deref(), Some(r#"{"truncated":true}"#));

    // A budget that does not exist cannot have a notice; `report` logs it and returns.
    assert!(
        try_report(&db, bank_failure("no-such-budget"))
            .await
            .is_err()
    );
    crate::report(&db, bank_failure("no-such-budget")).await;
}

#[test]
fn notices_codes_and_sources_are_distinct_slugs() {
    let is_slug = |value: &str| {
        !value.is_empty()
            && value
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let mut codes: Vec<&str> = codes::ALL.to_vec();
    assert!(codes.iter().all(|code| is_slug(code) && code.len() <= 64));
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), codes::ALL.len());
    assert!(Source::ALL.iter().all(|source| is_slug(source.as_str())));
}

#[tokio::test]
async fn resolve_takes_a_standing_notice_out_of_its_own_budgets_feed_only() {
    let (_dir, db) = database().await;
    let standing = |file: &str| {
        Notice::warning(
            Source::BankSync,
            codes::BANK_NEEDS_RECONNECT,
            "A bank connection needs to be connected again",
        )
        .for_budget(file)
    };
    try_report(&db, standing(KITCHEN)).await.unwrap();
    try_report(&db, standing(WORKSHOP)).await.unwrap();
    try_report(&db, bank_failure(KITCHEN)).await.unwrap();

    crate::resolve(
        &db,
        Source::BankSync,
        codes::BANK_NEEDS_RECONNECT,
        Some(KITCHEN),
    )
    .await;
    let left: Vec<(String, Option<String>)> = feed(&db, &NoticeScope::All)
        .await
        .into_iter()
        .map(|notice| (notice.code, notice.file_id))
        .collect();
    assert_eq!(left.len(), 2, "{left:?}");
    let workshop = Some(WORKSHOP.to_owned());
    assert!(left.contains(&(codes::BANK_NEEDS_RECONNECT.to_owned(), workshop)));
    let kitchen = Some(KITCHEN.to_owned());
    assert!(left.contains(&(codes::BANK_SYNC_FAILED.to_owned(), kitchen)));

    // Coming back after it was resolved is a new notice, counted from one.
    let again = try_report(&db, standing(KITCHEN)).await.unwrap();
    assert_eq!(again.count, 1);
    // Resolving what is not there, or the server's own, changes nothing.
    crate::resolve(&db, Source::BankSync, codes::BANK_NEEDS_RECONNECT, None).await;
    assert_eq!(feed(&db, &NoticeScope::All).await.len(), 3);
}

#[test]
fn notices_messages_say_what_happened_then_what_to_do_in_plain_words() {
    // Words of the server's own design, which mean nothing to the people who read the feed.
    const JARGON: [&str; 20] = [
        "lease",
        "sync log",
        "live copy",
        "working copy",
        "declared",
        "snapshot",
        "blob",
        "crdt",
        "sync group",
        "file id",
        "worker",
        "background pass",
        "intake",
        "taken in",
        "seed",
        "simplefin",
        "bridge",
        "out of tokens",
        "data directory",
        "reconcil",
    ];
    for message in crate::messages::every() {
        // What happened, a full stop, then what to do: a client may show the two apart.
        let (happened, next) = message.split_once(". ").unwrap_or((&message, ""));
        assert!(happened.len() > 20, "{message}");
        assert!(next.len() > 10 && next.ends_with('.'), "{message}");
        assert!(message.chars().count() <= 500, "{message}");
        let lower = message.to_lowercase();
        for term in JARGON {
            assert!(!lower.contains(term), "`{term}` in: {message}");
        }
    }
}
