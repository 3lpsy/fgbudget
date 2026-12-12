use chrono::{Duration, Utc};
use fgbudget_orm::DbConnection;
use fgbudget_orm::user::Role as UserRole;
use fgbudget_queries::{NewFile, NewUser, insert_file, insert_user};

use crate::{ConversationError, Conversations, NewMessage, Owner, Role, cleaned, title};

const HOME: &str = "budget-harbor";
const OTHER: &str = "budget-meadow";

struct World {
    _dir: tempfile::TempDir,
    db: DbConnection,
    ada: String,
    bo: String,
}

async fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&dir.path().join("server.db"))
        .await
        .unwrap();
    let mut ids = Vec::new();
    for (name, is_owner) in [("invented-ada", true), ("invented-bo", false)] {
        let user = NewUser {
            user_name: name.to_owned(),
            display_name: None,
            role: if is_owner {
                UserRole::Admin
            } else {
                UserRole::Basic
            },
            enabled: true,
            is_owner,
        };
        ids.push(insert_user(&db, user).await.unwrap().id);
    }
    for id in [HOME, OTHER] {
        let file = NewFile {
            id: id.to_owned(),
            group_id: format!("group-{id}"),
            sync_version: Some(2),
            name: "Invented".to_owned(),
            owner_id: ids[0].clone(),
        };
        insert_file(&db, file).await.unwrap();
    }
    let bo = ids.pop().unwrap();
    let ada = ids.pop().unwrap();
    World {
        _dir: dir,
        db,
        ada,
        bo,
    }
}

fn owner<'a>(file_id: &'a str, user_id: &'a str) -> Owner<'a> {
    Owner { file_id, user_id }
}

#[tokio::test]
async fn conversations_answer_only_their_owner_in_their_budget() {
    let world = world().await;
    let store = Conversations::new(world.db.clone());
    let now = Utc::now();
    let ada = owner(HOME, &world.ada);
    let made = store
        .start(ada, "How much went on groceries?", now)
        .await
        .unwrap();
    assert!(store.find(ada, &made.id).await.unwrap().is_some());
    let strangers = [owner(HOME, &world.bo), owner(OTHER, &world.ada)];
    for stranger in strangers {
        assert!(store.find(stranger, &made.id).await.unwrap().is_none());
        assert!(store.read(stranger, &made.id).await.unwrap().is_none());
        assert_eq!(
            store.begin_turn(stranger, &made.id, 5, now).await.unwrap(),
            None
        );
        assert!(!store.delete(stranger, &made.id).await.unwrap());
        assert!(store.page(stranger, None, 10).await.unwrap().is_empty());
    }
    assert!(store.delete(ada, &made.id).await.unwrap());
    assert!(store.find(ada, &made.id).await.unwrap().is_none());
    let malformed = store.find(ada, "no spaces allowed").await;
    assert!(matches!(malformed, Err(ConversationError::Invalid(_))));
}

#[tokio::test]
async fn turns_are_counted_once_each_up_to_the_limit_and_messages_read_in_order() {
    let world = world().await;
    let store = Conversations::new(world.db.clone());
    let now = Utc::now();
    let ada = owner(HOME, &world.ada);
    let made = store.start(ada, "first", now).await.unwrap();
    assert_eq!(
        store.begin_turn(ada, &made.id, 2, now).await.unwrap(),
        Some(1)
    );
    let person = NewMessage::text(Role::Person, "first\u{7}\u{202E} line\nsecond".to_owned());
    store.append(&made.id, 1, person, now).await.unwrap();
    let step = NewMessage {
        role: Role::Tool,
        text: None,
        tool: Some("list_accounts".to_owned()),
        arguments: Some("{}".to_owned()),
        outcome: Some("done".to_owned()),
        summary: Some("3 accounts".to_owned()),
        proposal_id: Some("not an id".to_owned()),
    };
    store.append(&made.id, 1, step, now).await.unwrap();
    let answer = NewMessage::text(Role::Assistant, "Three accounts.".to_owned());
    store.append(&made.id, 1, answer, now).await.unwrap();
    assert_eq!(
        store.begin_turn(ada, &made.id, 2, now).await.unwrap(),
        Some(2)
    );
    let full = store.begin_turn(ada, &made.id, 2, now).await;
    assert!(matches!(full, Err(ConversationError::Full(2))), "{full:?}");
    let (read, messages) = store.read(ada, &made.id).await.unwrap().unwrap();
    assert_eq!(read.turns, 2);
    let roles: Vec<Role> = messages.iter().map(|message| message.role).collect();
    assert_eq!(roles, [Role::Person, Role::Tool, Role::Assistant]);
    assert_eq!(messages[0].text.as_deref(), Some("first line\nsecond"));
    assert_eq!(messages[1].proposal_id, None, "a malformed id is not kept");
    assert_eq!(messages[1].summary.as_deref(), Some("3 accounts"));
}

#[tokio::test]
async fn a_page_is_last_changed_first_and_continues_from_its_cursor() {
    let world = world().await;
    let store = Conversations::new(world.db.clone());
    let start = Utc::now() - Duration::hours(3);
    let ada = owner(HOME, &world.ada);
    let mut made = Vec::new();
    for hour in 0..3 {
        let at = start + Duration::hours(hour);
        made.push(
            store
                .start(ada, &format!("asked {hour}"), at)
                .await
                .unwrap(),
        );
    }
    store
        .begin_turn(ada, &made[0].id, 9, Utc::now())
        .await
        .unwrap();
    let first = store.page(ada, None, 2).await.unwrap();
    let ids: Vec<&str> = first.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(
        ids,
        [&made[0].id, &made[2].id, &made[1].id],
        "one past the limit"
    );
    let after = Some((first[1].updated_at, first[1].id.clone()));
    let rest = store.page(ada, after, 2).await.unwrap();
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].id, made[1].id);
}

#[tokio::test]
async fn the_daily_count_is_the_users_own_and_retention_removes_old_conversations() {
    let world = world().await;
    let store = Conversations::new(world.db.clone());
    let now = Utc::now();
    let old = now - Duration::days(40);
    for (file, user, at) in [
        (HOME, &world.ada, now),
        (OTHER, &world.ada, now),
        (HOME, &world.bo, now),
        (HOME, &world.ada, old),
    ] {
        let made = store.start(owner(file, user), "asked", at).await.unwrap();
        let person = NewMessage::text(Role::Person, "asked".to_owned());
        store.append(&made.id, 1, person, at).await.unwrap();
        let answer = NewMessage::text(Role::Assistant, "answered".to_owned());
        store.append(&made.id, 1, answer, at).await.unwrap();
    }
    let day_ago = now - Duration::hours(24);
    assert_eq!(store.turns_since(&world.ada, day_ago).await.unwrap(), 2);
    assert_eq!(store.turns_since(&world.bo, day_ago).await.unwrap(), 1);
    assert_eq!(store.prune(now - Duration::days(30)).await.unwrap(), 1);
    let left = store.page(owner(HOME, &world.ada), None, 10).await.unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(
        store
            .turns_since(&world.ada, old - Duration::days(1))
            .await
            .unwrap(),
        2
    );
}

#[test]
fn titles_are_one_line_and_text_keeps_its_line_breaks() {
    assert_eq!(
        title("  Where did\n\tthe\u{200B} money go? "),
        "Where did the money go?"
    );
    let long = "word ".repeat(40);
    let cut = title(&long);
    assert!(cut.ends_with('…') && cut.chars().count() <= 81, "{cut}");
    assert_eq!(cleaned("a\u{0}b\r\nc\u{FEFF}", 100), "ab\nc");
    assert_eq!(cleaned("abcdef", 3), "abc");
}
