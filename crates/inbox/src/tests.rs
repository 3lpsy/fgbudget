use std::collections::HashMap;

use crate::InboxSettings;
use crate::resolve::Resolution;
use crate::suggest::from_history;

fn names() -> HashMap<String, String> {
    HashMap::from([
        ("food".to_owned(), "Food".to_owned()),
        ("pets".to_owned(), "Pets".to_owned()),
    ])
}

fn history(categories: &[&str]) -> Vec<String> {
    categories.iter().map(|id| (*id).to_owned()).collect()
}

#[test]
fn history_suggests_what_most_of_a_payees_past_says() {
    let settings = InboxSettings::default();
    let all = from_history(&history(&["food"; 4]), &names(), &settings).unwrap();
    assert_eq!((all.category_id.as_str(), all.confidence), ("food", 100));
    assert_eq!(all.reason, "Filed under Food 4 of the last 4 times");
    let most = history(&["food", "food", "pets", "food", "food"]);
    assert_eq!(
        from_history(&most, &names(), &settings).unwrap().confidence,
        80
    );
}

#[test]
fn history_is_silent_when_thin_split_or_about_a_deleted_category() {
    let settings = InboxSettings::default();
    assert!(from_history(&history(&["food", "food"]), &names(), &settings).is_none());
    let split = history(&["food", "pets", "food", "pets"]);
    assert!(from_history(&split, &names(), &settings).is_none());
    assert!(from_history(&history(&["gone"; 5]), &names(), &settings).is_none());
}

#[test]
fn settings_refuse_an_auto_apply_bar_below_the_sure_bar() {
    let settings = InboxSettings {
        sure_confidence: 80,
        auto_confidence: 60,
        ..InboxSettings::default()
    };
    assert!(settings.ensure_valid().is_err());
    assert!(InboxSettings::default().ensure_valid().is_ok());
}

#[test]
fn an_answer_is_stored_by_its_word() {
    let always = Resolution::Categorize {
        category_id: "food".to_owned(),
        always: true,
    };
    assert_eq!(always.word(), "always");
    assert_eq!(Resolution::KeepBoth.word(), "keep_both");
}

#[tokio::test]
async fn zone_inbox_dates_its_changes_by_the_day_in_the_configured_zone() {
    use std::sync::Arc;

    use chrono::{TimeZone, Utc};
    use fgbudget_bridge_fixtures::Home;
    use fgbudget_writes::Tz;

    use crate::Inbox;

    let home = Home::new().await;
    let inbox = |timezone| {
        let settings = InboxSettings {
            timezone,
            ..InboxSettings::default()
        };
        Inbox::new(home.db.clone(), Arc::clone(&home.budgets), None, settings).unwrap()
    };
    // 05:30 UTC on March 1 is 23:30 on February 28 in Chicago.
    let late = Utc.with_ymd_and_hms(2026, 3, 1, 5, 30, 0).unwrap();
    let there = inbox(Tz::America__Chicago).now(late).unwrap();
    let utc = inbox(Tz::UTC).now(late).unwrap();
    assert_eq!(there.today.to_string(), "2026-02-28");
    assert_eq!(utc.today.to_string(), "2026-03-01");
    assert_eq!(there.millis, utc.millis);
}

#[tokio::test]
async fn ask_limit_lets_one_request_of_a_file_in_and_times_the_next_out() {
    use std::time::Duration;

    use crate::on_request::{AskError, AskLimit};

    let limit = AskLimit::new(5, Duration::from_millis(50));
    let turn = limit.enter("a").await.unwrap();
    assert!(matches!(limit.enter("a").await, Err(AskError::Busy)));
    // Another budget is not kept waiting.
    assert!(limit.enter("b").await.is_ok());
    drop(turn);
    assert!(limit.enter("a").await.is_ok());
}

#[test]
fn ask_limit_counts_a_minute_of_questions_per_file_and_says_when_room_opens() {
    use std::time::Duration;

    use chrono::{TimeDelta, TimeZone, Utc};

    use crate::on_request::{AskError, AskLimit};

    let limit = AskLimit::new(3, Duration::ZERO);
    let start = Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap();
    let after = |secs| start + TimeDelta::seconds(secs);
    let wait_of = |asked: Result<(), AskError>| match asked {
        Err(AskError::RateLimited(wait)) => wait.as_secs(),
        _ => panic!("the questions were let through"),
    };
    limit.spend("a", 2, start).unwrap();
    limit.spend("a", 1, after(10)).unwrap();
    // One more fits when the first two leave the minute, three when the third does.
    assert_eq!(wait_of(limit.spend("a", 1, after(20))), 40);
    assert_eq!(wait_of(limit.spend("a", 3, after(20))), 50);
    limit.spend("b", 3, after(20)).unwrap();
    limit.spend("a", 2, after(60)).unwrap();
    assert_eq!(wait_of(limit.spend("a", 1, after(61))), 9);
}

#[tokio::test]
async fn auto_apply_leaves_alone_an_item_a_person_dismissed_while_the_model_was_asked() {
    use std::sync::Arc;

    use fgbudget_bridge_fixtures::{FILE, FOOD, Home, at};
    use fgbudget_orm::inbox_item::{Kind, RESOLUTION_DISMISSED};
    use fgbudget_queries::{NewInboxItem, open_inbox_item, resolve_inbox_item};
    use fgbudget_writes::live_file;

    use crate::Inbox;
    use crate::payload::{CategorizePayload, StoredSuggestion, write};

    let home = Home::new().await;
    let settings = InboxSettings {
        auto_apply: true,
        ..InboxSettings::default()
    };
    let inbox = Inbox::new(home.db.clone(), Arc::clone(&home.budgets), None, settings).unwrap();
    let day = at("2026-03-10");
    let id = home
        .enter("2026-03-05", -1234, Some("Pelican Grocery"), None)
        .await;
    let new = NewInboxItem {
        file_id: FILE.to_owned(),
        kind: Kind::Categorize,
        transaction_id: id.clone(),
        other_id: String::new(),
        payload: write(&CategorizePayload::default()).unwrap(),
    };
    let seen = open_inbox_item(&home.db, new, day).await.unwrap().unwrap();
    // The scan saw it open; the person dismissed it before the model answered.
    resolve_inbox_item(&home.db, seen.clone(), RESOLUTION_DISMISSED, day)
        .await
        .unwrap();
    let sure = CategorizePayload {
        suggestion: Some(StoredSuggestion {
            category_id: FOOD.to_owned(),
            confidence: 99,
            reason: "Looks like it".to_owned(),
        }),
        is_settled: true,
    };
    let (file, lease_id) = live_file(&home.db, FILE).await.unwrap();
    let about = home.transaction(&id).await.unwrap();
    let placed = inbox
        .place(&file, &lease_id, &about, Some(seen), &sure, day)
        .await
        .unwrap();
    assert_eq!(placed, None);
    assert_eq!(home.transaction(&id).await.unwrap().category, None);
}
