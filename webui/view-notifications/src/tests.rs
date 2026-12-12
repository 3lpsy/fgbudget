use fgbudget_webui_model::{BudgetRef, Notice, NoticeSeverity};
use fgbudget_webui_sitemap::Place;
use serde_json::json;

use crate::advice::{advice, link, parts};
use crate::detail::detail_lines;
use crate::group::{Entry, Shown, grouped};
use crate::words::{
    budget_label, group_line, humanized, marked_words, seen_line, source_name, unread_words, until,
    worst,
};

const NOW: i64 = 1_000_000;

fn notice(id: i64, source: &str, code: &str) -> Notice {
    Notice {
        id,
        severity: NoticeSeverity::Error,
        source: source.into(),
        code: code.into(),
        message: "The server's own sentence".into(),
        budget_id: Some("budget-home".into()),
        detail: None,
        count: 1,
        first_seen_at: NOW - 600,
        last_seen_at: NOW - 600,
        is_read: false,
    }
}

fn shown(id: i64, source: &str, code: &str) -> Shown {
    Shown {
        notice: notice(id, source, code),
        budget: String::new(),
    }
}

#[test]
fn notice_sources_have_names_a_person_would_use() {
    assert_eq!(source_name("bank-sync"), "Bank sync");
    assert_eq!(source_name("worker"), "Background work");
    assert_eq!(source_name("declared"), "Budget setup files");
    assert_eq!(source_name("sync"), "Sync");
    assert_eq!(source_name("new_part-of-it"), "New part of it");
    assert_eq!(humanized(""), "");
}

#[test]
fn notice_meta_line_is_one_plain_line() {
    let once = notice(1, "bank-sync", "bank-sync-failed");
    assert_eq!(seen_line(&once, "", NOW), "Bank sync · 10 min ago");
    assert_eq!(
        seen_line(&once, "Cabin", NOW),
        "Cabin · Bank sync · 10 min ago"
    );
    let mut often = once.clone();
    often.count = 3;
    often.first_seen_at = NOW - 2 * 86_400 - 600;
    assert_eq!(
        seen_line(&often, "", NOW),
        "Bank sync · 3 times in 2 days · latest 10 min ago"
    );
    often.first_seen_at = NOW - 5 * 3_600;
    assert_eq!(
        seen_line(&often, "", NOW),
        "Bank sync · 3 times in 5 hours · latest 10 min ago"
    );
    often.first_seen_at = NOW - 900;
    assert_eq!(
        seen_line(&often, "", NOW),
        "Bank sync · 3 times in the last hour · latest 10 min ago"
    );
    often.first_seen_at = NOW - 86_400 - 5;
    assert!(seen_line(&often, "", NOW).contains("3 times in 1 day"));
}

#[test]
fn notice_group_line_adds_up_its_members() {
    let mut first = notice(1, "bank-sync", "bank-sync-failed");
    first.count = 3;
    let mut second = notice(2, "bank-sync", "bank-sync-failed");
    second.count = 2;
    second.last_seen_at = NOW - 7_200;
    assert_eq!(
        group_line(&[first.clone(), second.clone()], NOW),
        "Bank sync · 2 notices · 5 times in all · latest 10 min ago"
    );
    assert_eq!(group_line(&[], NOW), "");
    second.severity = NoticeSeverity::Warning;
    assert_eq!(worst(&[second.clone(), first]), NoticeSeverity::Error);
    assert_eq!(worst(&[second]), NoticeSeverity::Warning);
    assert_eq!(worst(&[]), NoticeSeverity::Info);
}

#[test]
fn notice_until_reads_in_the_largest_unit() {
    assert_eq!(until(NOW, NOW + 5), "in a moment");
    assert_eq!(until(NOW, NOW + 480), "in 8 min");
    assert_eq!(until(NOW, NOW + 3_700), "in 1 hour");
    assert_eq!(until(NOW, NOW + 5 * 3_600), "in 5 hours");
    assert_eq!(until(NOW, NOW + 90_000), "in 1 day");
    assert_eq!(until(NOW, NOW + 3 * 86_400), "in 3 days");
    assert_eq!(until(NOW, NOW - 50), "in a moment");
}

#[test]
fn notice_budget_is_named_only_when_it_is_not_the_open_one() {
    let budgets = [BudgetRef {
        id: "budget-cabin".into(),
        name: "Cabin".into(),
        can_manage: false,
    }];
    let known = Some(&budgets[..]);
    assert_eq!(
        budget_label(Some("budget-home"), Some("budget-home"), known),
        ""
    );
    assert_eq!(
        budget_label(Some("budget-cabin"), Some("budget-home"), known),
        "Cabin"
    );
    assert_eq!(
        budget_label(Some("budget-lake"), Some("budget-home"), known),
        "Another budget"
    );
    assert_eq!(budget_label(None, Some("budget-home"), known), "");
    assert_eq!(
        budget_label(Some("budget-cabin"), Some("budget-home"), None),
        ""
    );
}

#[test]
fn notice_counts_are_said_in_words() {
    assert_eq!(unread_words(0), "No unread notifications");
    assert_eq!(unread_words(1), "1 unread notification");
    assert_eq!(unread_words(4), "4 unread notifications");
    assert_eq!(marked_words(0), "Nothing was unread");
    assert_eq!(marked_words(1), "Marked 1 as read");
    assert_eq!(marked_words(3), "Marked 3 as read");
}

#[test]
fn notice_message_is_shown_as_what_happened_and_what_to_do() {
    let mut bank = notice(1, "bank-sync", "bank-sync-failed");
    bank.message = "New transactions could not be fetched from a bank. It is tried again by \
                    itself; if it keeps failing, reconnect the bank in Accounts."
        .into();
    let told = advice(&bank, NOW);
    assert_eq!(
        told.happened,
        "New transactions could not be fetched from a bank"
    );
    assert_eq!(
        told.next,
        "It is tried again by itself; if it keeps failing, reconnect the bank in Accounts."
    );
    assert!(!told.is_reworded);
    // A key with a dot in it is not the end of a sentence.
    assert_eq!(
        parts("Ran out of room. Raise categorizer.max_tokens."),
        ("Ran out of room", "Raise categorizer.max_tokens.")
    );
    assert_eq!(parts("One sentence."), ("One sentence", ""));
}

#[test]
fn notice_advice_links_to_the_page_that_fixes_it() {
    let place = |code: &str| advice(&notice(1, "bank-sync", code), NOW).place;
    for code in [
        "bank-sync-failed",
        "bank-needs-reconnect",
        "bank-connection-failed",
        "bank-redirect-refused",
        "bank-setup-token-refused",
        "bank-seed-failed",
    ] {
        assert_eq!(place(code), Some(Place::Accounts), "{code}");
    }
    assert_eq!(place("mail-intake-failed"), None);
    assert_eq!(place("categorizer-not-answering"), Some(Place::Settings));
    assert_eq!(place("inbox-refresh-failed"), Some(Place::Inbox));
    assert_eq!(place("reserved-category-name"), Some(Place::Categories));
    assert_eq!(place("live-copy-rebuilt"), None);
}

#[test]
fn notice_log_link_is_for_admins_only() {
    let backup = advice(&notice(1, "worker", "backup-failed"), NOW);
    assert_eq!(link(&backup, true), Some(Place::Logs));
    assert_eq!(link(&backup, false), None);
    let bank = advice(&notice(1, "bank-sync", "bank-sync-failed"), NOW);
    assert_eq!(link(&bank, false), Some(Place::Accounts));
}

#[test]
fn notice_advice_adds_how_long_a_bank_still_waits() {
    let mut limit = notice(1, "bank-sync", "bank-request-limit");
    limit.message = "The bank was asked as often as it allows for today. Nothing to do: \
                     syncing starts again by itself."
        .into();
    let stored = advice(&limit, NOW);
    assert_eq!(
        stored.next,
        "Nothing to do: syncing starts again by itself."
    );
    assert!(!stored.is_reworded);
    limit.detail = Some(json!({ "retry_at": NOW + 3 * 3_600 }));
    let told = advice(&limit, NOW);
    assert_eq!(
        told.happened,
        "The bank was asked as often as it allows for today"
    );
    assert_eq!(
        told.next,
        "Nothing to do. Syncing starts again by itself in 3 hours."
    );
    assert!(told.is_reworded);
    // A wait that is over says nothing about time.
    limit.detail = Some(json!({ "retry_at": NOW - 60 }));
    assert!(!advice(&limit, NOW).is_reworded);
}

#[test]
fn notice_advice_for_a_refused_redirect_names_the_address_and_both_ways_out() {
    let mut refused = notice(1, "bank-sync", "bank-redirect-refused");
    refused.message = "A bank connection was sent to an address it may not use, and nothing \
                       was asked there. Connect the bank again in Accounts with a new setup \
                       token, or ask the person who runs the server to allow that address."
        .into();
    refused.detail = Some(json!({ "connection_id": "conn-1", "host": "elsewhere.example.test" }));
    let told = advice(&refused, NOW);
    assert_eq!(
        told.happened,
        "A bank connection was sent to an address it may not use, and nothing was asked there"
    );
    assert!(told.is_reworded);
    assert!(
        told.next.starts_with("If elsewhere.example.test is"),
        "{}",
        told.next
    );
    assert!(told.next.contains("simplefin.redirect_sibling_hosts"));
    assert!(told.next.ends_with("with a new setup token."));
    assert_eq!(told.place, Some(Place::Accounts));
    // An older notice without the host still reads.
    refused.detail = None;
    assert!(advice(&refused, NOW).next.starts_with("If that address is"));
}

#[test]
fn notice_of_one_sentence_keeps_it_and_still_says_what_next() {
    let mut unknown = notice(1, "storage", "storage-tidied");
    let told = advice(&unknown, NOW);
    assert_eq!(told.happened, "The server's own sentence");
    assert_eq!(told.place, None);
    assert_eq!(
        told.next,
        "If it keeps happening, tell the person who runs the server."
    );
    unknown.severity = NoticeSeverity::Info;
    assert_eq!(advice(&unknown, NOW).next, "Nothing to do.");
}

#[test]
fn notice_detail_reads_as_label_and_value_lines() {
    let mut bank = notice(1, "bank-sync", "bank-sync-failed");
    bank.detail = Some(json!({ "institution": "Harbor Credit Union", "status": 503 }));
    assert_eq!(
        detail_lines(&bank, NOW, false),
        vec![
            ("Institution".to_owned(), "Harbor Credit Union".to_owned()),
            ("Status".to_owned(), "503".to_owned()),
            ("First seen".to_owned(), "10 min ago".to_owned()),
            ("Code".to_owned(), "bank-sync-failed".to_owned()),
        ]
    );
    bank.detail = Some(json!("free text"));
    let reworded = detail_lines(&bank, NOW, true);
    assert_eq!(reworded.len(), 3);
    assert_eq!(
        reworded[1],
        (
            "The server's words".to_owned(),
            "The server's own sentence".to_owned()
        )
    );
}

#[test]
fn notice_detail_lists_each_problem_and_says_times_as_distances() {
    let mut invalid = notice(1, "declared", "declared-invalid");
    invalid.detail = Some(json!({
        "broken": 2,
        "problems": [
            { "file": "household.toml", "path": "groups[2].name" },
            { "file": "cabin.toml", "path": "accounts[0].kind" },
        ],
    }));
    let lines = detail_lines(&invalid, NOW, false);
    assert_eq!(lines[0], ("Problems".to_owned(), "2".to_owned()));
    assert_eq!(
        lines[1],
        (
            "Problem 1".to_owned(),
            "File: household.toml, Path: groups[2].name".to_owned()
        )
    );
    assert_eq!(lines[2].0, "Problem 2");
    let mut limit = notice(2, "bank-sync", "bank-request-limit");
    limit.detail = Some(json!({ "retry_at": NOW + 600, "tags": ["a", "b"], "done": true }));
    let lines = detail_lines(&limit, NOW, false);
    assert!(lines.contains(&("Next try".to_owned(), "in 10 min".to_owned())));
    assert!(lines.contains(&("Tags".to_owned(), "a, b".to_owned())));
    assert!(lines.contains(&("Done".to_owned(), "Yes".to_owned())));
}

#[test]
fn notice_rows_that_share_source_and_code_fold_into_one_entry() {
    let entries = grouped(vec![
        shown(1, "bank-sync", "bank-sync-failed"),
        shown(2, "worker", "mail-intake-failed"),
        shown(3, "bank-sync", "bank-sync-failed"),
        shown(4, "worker", "bank-sync-failed"),
    ]);
    assert_eq!(entries.len(), 3);
    let Entry::Many(folded) = &entries[0] else {
        panic!("the first entry is not a group");
    };
    let ids: Vec<i64> = folded.iter().map(|shown| shown.notice.id).collect();
    assert_eq!(ids, [1, 3]);
    assert_eq!(entries[0].key(), "many-bank-sync-bank-sync-failed");
    assert_eq!(
        entries[1],
        Entry::One(shown(2, "worker", "mail-intake-failed"))
    );
    assert_eq!(entries[1].key(), "one-2");
    assert_eq!(entries[2].key(), "one-4");
    assert!(grouped(Vec::new()).is_empty());
}
