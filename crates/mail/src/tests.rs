use chrono::{DateTime, Duration, NaiveDate, Utc};
use fgbudget_mail_read::{Found, Line, Reading, Source};
use fgbudget_mail_rules::{Actions, ConditionKind, StoredCondition};
use fgbudget_orm::DbConnection;
use fgbudget_orm::user::Role;
use fgbudget_queries::{NewFile, NewUser, insert_file, insert_user};

use crate::{
    Choice, Correction, IgnoredBy, Inserted, MailError, MessagePage, NewAttachment, NewMessage,
    NewRule, Outcome, Reason, RuleEdit, Settled, State, attachment_bytes, attachments,
    count_messages, create_rule, delete_messages, delete_rule, fill_details, find_details,
    find_message, insert_message, list_rules, mail_by_transaction, message_text, move_rule,
    page_messages, prune_contents, prune_refused, put_details, set_ignored, set_match_aside,
    settle, spoken_for, update_rule,
};

const HOME: &str = "budget-harbor";
const OTHER: &str = "budget-meadow";

async fn database() -> (tempfile::TempDir, DbConnection) {
    let dir = tempfile::tempdir().expect("a directory");
    let db = fgbudget_migrations::connect(&dir.path().join("server.db"))
        .await
        .expect("migrated");
    let owner = NewUser {
        user_name: "invented-owner".to_owned(),
        display_name: None,
        role: Role::Admin,
        enabled: true,
        is_owner: true,
    };
    let owner = insert_user(&db, owner).await.expect("a user");
    for id in [HOME, OTHER] {
        let file = NewFile {
            id: id.to_owned(),
            group_id: format!("group-{id}"),
            sync_version: Some(2),
            name: "Invented".to_owned(),
            owner_id: owner.id.clone(),
        };
        insert_file(&db, file).await.expect("a file");
    }
    (dir, db)
}

fn at(minutes: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_773_000_000, 0).unwrap_or_default() + Duration::minutes(minutes)
}

fn message(file: &str, key: &str, minutes: i64) -> NewMessage {
    NewMessage {
        file_id: file.to_owned(),
        object_key: Some(format!("inbound/{key}")),
        message_id: Some(format!("<{key}@example.test>")),
        received_at: at(minutes),
        sender: Some("orders@harborbooks.test".to_owned()),
        sender_name: Some("Harbor Books".to_owned()),
        forwarder: Some("robin@example.test".to_owned()),
        recipient: Some("mail@in.example.test".to_owned()),
        subject: format!("Your order {key}"),
        text: "Total 14.37".to_owned(),
        attachments: vec![
            NewAttachment {
                name: "receipt.pdf".to_owned(),
                content_type: "application/pdf".to_owned(),
                size: 4,
                bytes: Some(b"%PDF".to_vec()),
            },
            NewAttachment {
                name: "movie.mov".to_owned(),
                content_type: "video/quicktime".to_owned(),
                size: 90_000_000,
                bytes: None,
            },
        ],
        is_refused: false,
    }
}

async fn inserted(db: &DbConnection, new: NewMessage) -> String {
    match insert_message(db, new, at(0)).await.expect("inserted") {
        Inserted::New(id) => id,
        Inserted::Known(id) => panic!("already known as {id}"),
    }
}

#[tokio::test]
async fn a_message_is_kept_once_with_its_text_and_files() {
    let (_dir, db) = database().await;
    let id = inserted(&db, message(HOME, "m1", 0)).await;
    let again = insert_message(&db, message(HOME, "m1", 0), at(1))
        .await
        .expect("checked");
    assert_eq!(again, Inserted::Known(id.clone()));
    let same_message_id = NewMessage {
        object_key: Some("inbound/other".to_owned()),
        ..message(HOME, "m1", 0)
    };
    assert_eq!(
        insert_message(&db, same_message_id, at(1)).await.ok(),
        Some(Inserted::Known(id.clone()))
    );
    let found = find_message(&db, HOME, &id)
        .await
        .expect("read")
        .expect("there");
    assert_eq!(found.state, State::Pending);
    assert_eq!(found.attachment_count, 2);
    assert!(
        find_message(&db, OTHER, &id).await.expect("read").is_none(),
        "another budget's"
    );
    assert_eq!(
        message_text(&db, &id).await.expect("read").as_deref(),
        Some("Total 14.37")
    );
    let files = attachments(&db, &id).await.expect("read");
    assert_eq!(
        files.iter().map(|file| file.is_kept).collect::<Vec<_>>(),
        [true, false]
    );
    assert_eq!(
        attachment_bytes(&db, &id, 0)
            .await
            .expect("read")
            .map(|(_, bytes)| bytes),
        Some(b"%PDF".to_vec())
    );
    assert!(attachment_bytes(&db, &id, 1).await.expect("read").is_none());
    let refused = NewMessage {
        is_refused: true,
        ..message(HOME, "m2", 1)
    };
    let refused = inserted(&db, refused).await;
    let refused = find_message(&db, HOME, &refused)
        .await
        .expect("read")
        .expect("there");
    assert_eq!(
        (refused.state, refused.ignored_by),
        (State::Ignored, Some(IgnoredBy::Refused))
    );
    assert_eq!(refused.subject, "");
    assert!(
        message_text(&db, &refused.id)
            .await
            .expect("read")
            .is_none()
    );
}

#[tokio::test]
async fn settling_writes_the_reading_unless_the_message_moved() {
    let (_dir, db) = database().await;
    let id = inserted(&db, message(HOME, "m1", 0)).await;
    let seen = find_message(&db, HOME, &id)
        .await
        .expect("read")
        .expect("there");
    let reading = Reading {
        merchant: Some(Found::new("Harbor Books".to_owned(), Source::Pattern)),
        amount: Some(Found::new(-1437, Source::Model)),
        date: Some(Found::new(
            NaiveDate::from_ymd_opt(2026, 3, 8).unwrap_or_default(),
            Source::Pattern,
        )),
        order_number: None,
        lines: vec![Line {
            text: "Paperback".to_owned(),
            amount: 1437,
        }],
        extra: Some(0),
    };
    let choice = Choice {
        category_id: Some("cat-books".to_owned()),
        ..Choice::default()
    };
    let settled = |outcome| Settled {
        pending_proposal: false,
        reading: &reading,
        choice: &choice,
        rule_id: Some("rule-1"),
        outcome,
    };
    let several = Outcome::Attention {
        reason: Reason::SeveralMatches,
        candidates: vec!["t1".to_owned(), "t2".to_owned()],
        attempts: 0,
    };
    assert!(
        settle(&db, (HOME, &id, seen.updated_at), settled(several), at(5))
            .await
            .expect("written")
    );
    let waiting = find_message(&db, HOME, &id)
        .await
        .expect("read")
        .expect("there");
    assert_eq!(waiting.reason, Some(Reason::SeveralMatches));
    assert_eq!(waiting.candidates, ["t1", "t2"]);
    assert_eq!(waiting.reading, reading);
    assert_eq!(waiting.choice, choice);
    let stale = Outcome::Matched {
        transaction_id: "t1".to_owned(),
    };
    assert!(
        !settle(&db, (HOME, &id, seen.updated_at), settled(stale), at(6))
            .await
            .expect("checked")
    );
    let matched = Outcome::Matched {
        transaction_id: "t1".to_owned(),
    };
    assert!(
        settle(
            &db,
            (HOME, &id, waiting.updated_at),
            settled(matched),
            at(7)
        )
        .await
        .expect("written")
    );
    assert_eq!(
        spoken_for(&db, HOME)
            .await
            .expect("read")
            .into_iter()
            .collect::<Vec<_>>(),
        ["t1"]
    );
    let tied = mail_by_transaction(&db, HOME, &["t1".to_owned(), "t9".to_owned()])
        .await
        .expect("read");
    assert_eq!(tied.get("t1"), Some(&id));
    assert_eq!(tied.len(), 1);
    // Set aside only from the transaction it is matched to, and only once.
    let aside = |transaction: &'static str| set_match_aside(&db, (HOME, &id), transaction, at(8));
    assert!(!aside("t2").await.expect("checked"), "not its transaction");
    assert!(aside("t1").await.expect("written"));
    assert!(!aside("t1").await.expect("checked"), "already set aside");
    let untied = find_message(&db, HOME, &id)
        .await
        .expect("read")
        .expect("there");
    assert_eq!(
        (untied.state, untied.reason, untied.transaction_id),
        (State::Attention, Some(Reason::NotAMatch), None)
    );
    assert!(spoken_for(&db, HOME).await.expect("read").is_empty());
}

#[tokio::test]
async fn pages_counts_ignores_and_deletes() {
    let (_dir, db) = database().await;
    let mut ids = Vec::new();
    for minute in 0..5 {
        ids.push(inserted(&db, message(HOME, &format!("m{minute}"), minute)).await);
    }
    inserted(&db, message(OTHER, "elsewhere", 9)).await;
    let first = page_messages(
        &db,
        HOME,
        &MessagePage {
            limit: 2,
            ..MessagePage::default()
        },
    )
    .await
    .expect("a page");
    assert_eq!(first.len(), 3, "one past the limit");
    assert_eq!(first[0].id, ids[4], "newest first");
    let after = Some((first[1].received_at, first[1].id.clone()));
    let second = page_messages(
        &db,
        HOME,
        &MessagePage {
            limit: 2,
            after,
            ..MessagePage::default()
        },
    )
    .await
    .expect("a page");
    assert_eq!(second[0].id, ids[2]);
    let search = Some("ORDER M3".to_owned());
    let found = page_messages(
        &db,
        HOME,
        &MessagePage {
            limit: 10,
            search,
            ..MessagePage::default()
        },
    )
    .await
    .expect("a page");
    assert_eq!(
        found.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        [ids[3].as_str()]
    );
    let wildcard = Some("100%_".to_owned());
    assert!(
        page_messages(
            &db,
            HOME,
            &MessagePage {
                limit: 10,
                search: wildcard,
                ..MessagePage::default()
            }
        )
        .await
        .expect("a page")
        .is_empty()
    );
    let picked = crate::find_messages(&db, HOME, &ids[..2])
        .await
        .expect("read");
    assert_eq!(
        set_ignored(&db, &picked, true, at(10))
            .await
            .expect("ignored"),
        2
    );
    let counts = count_messages(&db, HOME).await.expect("counted");
    assert_eq!((counts.pending, counts.ignored), (3, 2));
    let picked = crate::find_messages(&db, HOME, &ids[..2])
        .await
        .expect("read");
    assert_eq!(
        set_ignored(&db, &picked, false, at(11))
            .await
            .expect("restored"),
        2
    );
    assert_eq!(count_messages(&db, HOME).await.expect("counted").pending, 5);
    let foreign = inserted(&db, message(OTHER, "foreign", 3)).await;
    let asked = vec![ids[0].clone(), foreign.clone()];
    assert_eq!(
        delete_messages(&db, HOME, &asked).await.expect("deleted"),
        1
    );
    assert!(
        find_message(&db, OTHER, &foreign)
            .await
            .expect("read")
            .is_some(),
        "another budget's stays"
    );
}

#[tokio::test]
async fn corrections_retention_and_details() {
    let (_dir, db) = database().await;
    let old = inserted(&db, message(HOME, "old", 0)).await;
    let seen = find_message(&db, HOME, &old)
        .await
        .expect("read")
        .expect("there");
    let correction = Correction {
        amount: Some(-999),
        merchant: Some(None),
        ..Correction::default()
    };
    correction
        .apply(&db, &seen, at(1))
        .await
        .expect("corrected");
    let corrected = find_message(&db, HOME, &old)
        .await
        .expect("read")
        .expect("there");
    assert_eq!(
        corrected.reading.amount,
        Some(Found::new(-999, Source::Person))
    );
    assert_eq!(corrected.reading.merchant, None);
    assert_eq!(
        prune_contents(&db, at(0) + Duration::seconds(1))
            .await
            .expect("pruned"),
        1
    );
    assert!(message_text(&db, &old).await.expect("read").is_none());
    assert_eq!(
        attachments(&db, &old)
            .await
            .expect("read")
            .iter()
            .filter(|file| file.is_kept)
            .count(),
        0
    );
    assert!(
        find_message(&db, HOME, &old).await.expect("read").is_some(),
        "the row stays"
    );
    // A refused row holds only who tried: it goes with retention, a newer one stays.
    let refused = |key: &str| NewMessage {
        is_refused: true,
        ..message(HOME, key, 0)
    };
    let stale = inserted(&db, refused("stale")).await;
    let recent = match insert_message(&db, refused("recent"), at(10)).await {
        Ok(Inserted::New(id)) => id,
        other => panic!("not inserted: {other:?}"),
    };
    let cutoff = at(0) + Duration::seconds(1);
    assert_eq!(prune_refused(&db, cutoff).await.expect("pruned"), 1);
    assert!(
        find_message(&db, HOME, &stale)
            .await
            .expect("read")
            .is_none()
    );
    assert!(
        find_message(&db, HOME, &recent)
            .await
            .expect("read")
            .is_some()
    );
    assert!(find_message(&db, HOME, &old).await.expect("read").is_some());
    assert!(
        fill_details(&db, HOME, "t1", "From mail", at(2))
            .await
            .expect("filled")
    );
    assert!(
        !fill_details(&db, HOME, "t1", "Again", at(3))
            .await
            .expect("kept")
    );
    put_details(&db, HOME, "t1", "A person's words", at(4))
        .await
        .expect("put");
    assert_eq!(
        find_details(&db, HOME, "t1")
            .await
            .expect("read")
            .map(|details| details.text),
        Some("A person's words".to_owned())
    );
    assert!(
        find_details(&db, OTHER, "t1")
            .await
            .expect("read")
            .is_none()
    );
    put_details(&db, HOME, "t1", "", at(5))
        .await
        .expect("removed");
    assert!(find_details(&db, HOME, "t1").await.expect("read").is_none());
    let too_long = "x".repeat(20_001);
    assert!(matches!(
        put_details(&db, HOME, "t1", &too_long, at(6)).await,
        Err(MailError::Invalid(_))
    ));
}

fn rule(name: &str, position: Option<u32>) -> NewRule {
    NewRule {
        name: name.to_owned(),
        conditions: vec![StoredCondition {
            kind: ConditionKind::SenderEndsWith,
            value: "example.test".to_owned(),
        }],
        actions: Actions::default(),
        position,
    }
}

#[tokio::test]
async fn rules_keep_a_dense_order() {
    let (_dir, db) = database().await;
    let a = create_rule(&db, HOME, rule("A", None), at(0))
        .await
        .expect("made");
    let b = create_rule(&db, HOME, rule("B", None), at(1))
        .await
        .expect("made");
    let c = create_rule(&db, HOME, rule("C", Some(0)), at(2))
        .await
        .expect("made");
    let names = |rules: Vec<crate::StoredRule>| {
        rules
            .into_iter()
            .map(|rule| (rule.name, rule.position))
            .collect::<Vec<_>>()
    };
    let order = names(list_rules(&db, HOME).await.expect("listed"));
    assert_eq!(
        order,
        [
            ("C".to_owned(), 0),
            ("A".to_owned(), 1),
            ("B".to_owned(), 2)
        ]
    );
    move_rule(&db, HOME, &c.id, 9, at(3))
        .await
        .expect("moved")
        .expect("there");
    assert_eq!(
        names(list_rules(&db, HOME).await.expect("listed"))[2].0,
        "C"
    );
    assert!(delete_rule(&db, HOME, &a.id, at(4)).await.expect("deleted"));
    assert_eq!(
        names(list_rules(&db, HOME).await.expect("listed")),
        [("B".to_owned(), 0), ("C".to_owned(), 1)]
    );
    assert!(
        !delete_rule(&db, OTHER, &b.id, at(5))
            .await
            .expect("checked"),
        "another budget's rule"
    );
    let edit = RuleEdit {
        conditions: Some(vec![StoredCondition {
            kind: ConditionKind::SubjectMatches,
            value: "(".to_owned(),
        }]),
        ..RuleEdit::default()
    };
    assert!(matches!(
        update_rule(&db, HOME, &b.id, edit, at(6)).await,
        Err(MailError::Rule(_))
    ));
    assert!(list_rules(&db, "bad id\n").await.is_err());
}
