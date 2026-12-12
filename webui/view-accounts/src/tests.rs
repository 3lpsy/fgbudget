use fgbudget_webui_model::{
    Account, AccountKind, AccountSync, BackendError, BankConnection, BankInstitution,
    BankRangeAccount, BankRangeReturned, BankSkip, Date, ProviderAccount, SyncRequest,
    SyncRequestState, SyncState,
};

use crate::access::{BankAccess, bank_access, owner_only_words};
use crate::edit::closing_words;
use crate::groups::{bank_groups, institution_words, offered_groups};
use crate::link_rows::feeds_line;
use crate::links::linked_words;
use crate::plan::{Choice, NEW, guess_kind, plan, targets};
use crate::range_words::{
    RangeTool, csv_href, default_span, duplicates_words, imported_words, name_of, reason_words,
    returned_words, span,
};
use crate::reconcile::reconciled_words;
use crate::refusal::{account_refusal, bank_refusal};
use crate::requests::{nearly_spent_words, requests_line};
use crate::status::{
    BANKS_OFF, CONNECTION, bank_balance_words, bank_line, difference, empty_words, fed_by,
    link_words, net_cash, status_line, status_parts,
};
use crate::sync_note::{Asked, SyncNote, sync_note};
use crate::wait::{
    GIVE_UP_SECS, Patience, STILL_ASKING_SECS, link_wait_words, patience, sync_wait_words,
    wait_length,
};

fn account(state: SyncState) -> Account {
    Account {
        id: "acct".into(),
        name: "Checking".into(),
        kind: AccountKind::Checking,
        on_budget: true,
        closed: false,
        balance: 294_000,
        cleared_balance: 290_000,
        uncleared_count: 2,
        pending_count: 0,
        last_reconciled: None,
        updated: None,
        sync: AccountSync {
            state,
            connection_id: None,
            last_sync_at: Some(520),
            message: None,
            bank_balance: None,
            bank_balance_at: None,
            difference: None,
            institution: None,
        },
    }
}

#[test]
fn the_status_line_says_how_fresh_the_account_is() {
    let today: Date = "2026-11-16".parse().unwrap();
    assert_eq!(
        status_line(&account(SyncState::Ok), 1_000, today),
        ("Synced 8 min ago".to_owned(), false)
    );
    let mut pending = account(SyncState::Ok);
    pending.pending_count = 2;
    assert_eq!(
        status_line(&pending, 1_000, today).0,
        "Synced 8 min ago, 2 pending"
    );
    assert_eq!(
        status_line(&account(SyncState::NeedsReconnect), 1_000, today),
        ("Bank link expired".to_owned(), true)
    );
    let mut manual = account(SyncState::Manual);
    manual.updated = Some("2026-11-01".parse().unwrap());
    assert_eq!(
        status_line(&manual, 1_000, today).0,
        "Manual, updated Sun Nov 1"
    );
    // Today is said in one word: the day's full label does not fit a phone's row.
    manual.updated = Some(today);
    assert_eq!(
        status_line(&manual, 1_000, today).0,
        "Manual, updated today"
    );
    manual.updated = None;
    assert_eq!(status_line(&manual, 1_000, today).0, "Manual");
    assert_eq!(
        status_line(&account(SyncState::Syncing), 1_000, today).0,
        "Syncing\u{2026}"
    );
    let mut failed = account(SyncState::Failed);
    failed.sync.message = Some("The bank did not answer".into());
    // Why is the connection's to say; the account keeps saying how old its numbers are.
    assert_eq!(
        status_line(&failed, 1_000, today),
        ("Last synced 8 min ago".to_owned(), false)
    );
    failed.sync.last_sync_at = None;
    assert_eq!(status_line(&failed, 1_000, today).0, "Not synced yet");
}

#[test]
fn status_parts_keep_what_the_bank_says_apart_as_a_difference() {
    let today: Date = "2026-11-16".parse().unwrap();
    let mut differs = account(SyncState::Ok);
    differs.pending_count = 2;
    differs.sync.bank_balance = Some(291_250);
    differs.sync.difference = Some(1_250);
    assert_eq!(
        status_parts(&differs, 1_000, today),
        (
            "Synced 8 min ago, 2 pending".to_owned(),
            Some("bank says 2,912.50".to_owned()),
            false
        )
    );
    // The bank and the account agree, or the bank was never read: the line alone.
    differs.sync.difference = Some(0);
    assert_eq!(status_parts(&differs, 1_000, today).1, None);
    differs.sync.difference = None;
    assert_eq!(status_parts(&differs, 1_000, today).1, None);
    assert_eq!(status_parts(&account(SyncState::Ok), 1_000, today).1, None);
    // A link that needs someone says that, never a stale figure beside it.
    let mut expired = account(SyncState::NeedsReconnect);
    expired.sync.bank_balance = Some(291_250);
    expired.sync.difference = Some(1_250);
    assert_eq!(
        status_parts(&expired, 1_000, today),
        ("Bank link expired".to_owned(), None, true)
    );
}

fn fed(id: &str, connection: &str, institution: Option<&str>) -> Account {
    let mut account = account(SyncState::Ok);
    account.id = id.into();
    account.sync.connection_id = Some(connection.into());
    account.sync.institution = institution.map(Into::into);
    account
}

fn reaching(institutions: &[(&str, u32)]) -> BankConnection {
    let mut connection = bank("conn", SyncState::Ok, Some(520));
    connection.institutions = institutions
        .iter()
        .map(|(name, account_count)| BankInstitution {
            name: (*name).into(),
            domain: None,
            account_count: *account_count,
        })
        .collect();
    connection
}

/// Each group's line and the ids of its accounts.
fn grouped(
    connection: &BankConnection,
    accounts: &[Account],
) -> Vec<(Option<String>, Vec<String>)> {
    bank_groups(connection, accounts)
        .into_iter()
        .map(|group| {
            let ids = group.accounts.into_iter().map(|account| account.id);
            (group.title, ids.collect())
        })
        .collect()
}

#[test]
fn bank_groups_put_each_account_under_its_institution_with_its_count() {
    let connection = reaching(&[("Harbor Credit Union", 3), ("Kestrel Card", 2)]);
    let accounts = [
        fed("a", "conn", Some("Harbor Credit Union")),
        fed("b", "conn", Some("Kestrel Card")),
        fed("c", "conn", Some("Harbor Credit Union")),
        // Another connection's account and a manual one are not this connection's.
        fed("d", "elsewhere", Some("Harbor Credit Union")),
        account(SyncState::Manual),
    ];
    assert_eq!(
        grouped(&connection, &accounts),
        [
            (
                Some("Harbor Credit Union: 3 accounts".to_owned()),
                vec!["a".to_owned(), "c".to_owned()]
            ),
            (
                Some("Kestrel Card: 2 accounts".to_owned()),
                vec!["b".to_owned()]
            ),
        ]
    );
    assert_eq!(
        institution_words("Kestrel Card", 1),
        "Kestrel Card: 1 account"
    );
}

#[test]
fn bank_groups_without_a_known_institution_stand_under_the_connection() {
    let accounts = [fed("a", "conn", None), fed("b", "conn", None)];
    assert_eq!(
        grouped(&reaching(&[]), &accounts),
        [(None, vec!["a".to_owned(), "b".to_owned()])]
    );
    // A connection that feeds nothing has no group at all.
    assert!(bank_groups(&reaching(&[]), &[]).is_empty());
}

#[test]
fn bank_groups_keep_an_account_of_no_institution_last_under_other() {
    let connection = reaching(&[("Kestrel Card", 1)]);
    let accounts = [
        fed("a", "conn", None),
        fed("b", "conn", Some("Kestrel Card")),
        fed("c", "conn", Some("A bank the connection does not list")),
    ];
    assert_eq!(
        grouped(&connection, &accounts),
        [
            (
                Some("Kestrel Card: 1 account".to_owned()),
                vec!["b".to_owned()]
            ),
            (
                Some("Other: 2 accounts".to_owned()),
                vec!["a".to_owned(), "c".to_owned()]
            ),
        ]
    );
}

#[test]
fn offered_groups_keep_each_row_at_its_place_in_the_banks_list() {
    let at = |external_id: &str, institution: Option<&str>| {
        let mut row = offered(external_id, "Daily Checking", None);
        row.institution = institution.map(Into::into);
        row
    };
    let rows = [
        at("H-1", Some("Harbor Credit Union")),
        at("X-1", None),
        at("K-1", Some("Kestrel Card")),
        at("H-2", Some("Harbor Credit Union")),
    ];
    let shown: Vec<(Option<String>, Vec<usize>)> = offered_groups(&rows)
        .into_iter()
        .map(|group| {
            let places = group.rows.into_iter().map(|(index, _)| index);
            (group.heading, places.collect())
        })
        .collect();
    assert_eq!(
        shown,
        [
            (Some("Harbor Credit Union".to_owned()), vec![0, 3]),
            (Some("Kestrel Card".to_owned()), vec![2]),
            (Some("Other".to_owned()), vec![1]),
        ]
    );
    // A bank that names no institution gets one group and no heading.
    let plain = offered_groups(&[at("X-1", None), at("X-2", None)]);
    assert_eq!(plain.len(), 1);
    assert_eq!(
        (plain[0].heading.as_deref(), plain[0].rows.len()),
        (None, 2)
    );
    assert!(offered_groups(&[]).is_empty());
}

#[test]
fn link_wait_the_sheet_says_it_still_asks_then_stops_waiting() {
    assert_eq!((STILL_ASKING_SECS, GIVE_UP_SECS), (5, 20));
    assert_eq!(patience(0), Patience::Asking);
    assert_eq!(patience(4), Patience::Asking);
    assert_eq!(patience(5), Patience::StillAsking);
    assert_eq!(patience(19), Patience::StillAsking);
    assert_eq!(patience(20), Patience::GaveUp);
    assert_eq!(patience(600), Patience::GaveUp);
    // The line keeps its place while it has nothing to say.
    assert_eq!(Patience::Asking.words(), "");
    assert_eq!(
        Patience::StillAsking.words(),
        "Still asking the bank\u{2026}"
    );
    assert_eq!(
        Patience::GaveUp.words(),
        "The bank did not answer. Nothing was changed."
    );
}

#[test]
fn banks_a_linked_account_says_how_its_link_stands_in_a_word() {
    assert_eq!(link_words(SyncState::Ok), ("Linked", false));
    assert_eq!(link_words(SyncState::Syncing), ("Syncing\u{2026}", false));
    assert_eq!(
        link_words(SyncState::NeedsReconnect),
        ("Needs a new sign-in", true)
    );
    // A failed sync is said once, on the connection.
    assert_eq!(link_words(SyncState::Failed), ("Linked", false));
    assert_eq!(
        bank_balance_words(Some(1_000 - 10 * 3_600), 1_000),
        "at the bank, 10 hours ago"
    );
    assert_eq!(bank_balance_words(None, 1_000), "at the bank");
}

#[test]
fn reconciling_adjusts_by_what_the_statement_differs_from_cleared() {
    assert_eq!(difference(&account(SyncState::Ok), 290_000), 0);
    assert_eq!(difference(&account(SyncState::Ok), 289_250), -750);
}

#[test]
fn an_edit_sends_only_what_changed_and_a_closing_account_never_offers_itself() {
    let mut savings = account(SyncState::Manual);
    savings.id = "acct-2".into();
    let accounts = [account(SyncState::Manual), savings];
    let checking = &accounts[0];
    assert!(
        crate::edit::patch(
            checking,
            &format!(" {} ", checking.name),
            checking.kind,
            checking.on_budget
        )
        .is_none()
    );
    assert!(crate::edit::patch(checking, "", checking.kind, checking.on_budget).is_none());
    let patch = crate::edit::patch(
        checking,
        "Everyday",
        AccountKind::Savings,
        checking.on_budget,
    )
    .unwrap();
    assert_eq!(
        (patch.name.as_deref(), patch.kind, patch.on_budget),
        (Some("Everyday"), Some(AccountKind::Savings), None)
    );
    let others = crate::closed::others(&accounts, &checking.id);
    assert_eq!(others.len(), accounts.len() - 1);
    assert!(others.iter().all(|(id, _)| *id != checking.id));
}

fn offered(external_id: &str, name: &str, account_id: Option<&str>) -> ProviderAccount {
    ProviderAccount {
        external_id: external_id.into(),
        name: name.into(),
        institution: None,
        institution_domain: None,
        currency: "USD".into(),
        balance: Some(184_250),
        account_id: account_id.map(Into::into),
        sync_start: account_id.map(|_| "2026-08-18".parse().unwrap()),
    }
}

fn choice(target: &str, start: &str) -> Choice {
    Choice {
        target: target.into(),
        start: start.into(),
    }
}

#[test]
fn banks_a_bank_line_counts_its_accounts_and_says_how_the_sync_went() {
    let mut bank = BankConnection {
        id: "conn".into(),
        institution: "Larkspur Credit Union".into(),
        institutions: Vec::new(),
        state: SyncState::Ok,
        last_sync_at: None,
        message: None,
        account_ids: Vec::new(),
        requests_used: 0,
        requests_limit: 0,
        request_frees_at: None,
    };
    assert_eq!(
        bank_line(&bank, 1_000),
        ("No account linked. Not synced yet".to_owned(), false)
    );
    bank.account_ids = vec!["a".into(), "b".into()];
    bank.last_sync_at = Some(520);
    assert_eq!(bank_line(&bank, 1_000).0, "2 accounts. Synced 8 min ago");
    bank.state = SyncState::Syncing;
    assert_eq!(bank_line(&bank, 1_000).0, "2 accounts. Syncing\u{2026}");
    bank.state = SyncState::NeedsReconnect;
    assert_eq!(
        bank_line(&bank, 1_000),
        ("2 accounts. Needs a new sign-in".to_owned(), true)
    );
    bank.state = SyncState::Failed;
    bank.message = Some("The bank did not answer".into());
    assert_eq!(
        bank_line(&bank, 1_000),
        (
            "2 accounts. The bank did not answer. Last worked 8 min ago".to_owned(),
            true
        )
    );
    bank.message = Some(
        "The bank bridge sent us to another address (bridge.example.test). Nothing was sent there."
            .into(),
    );
    bank.last_sync_at = None;
    assert_eq!(
        bank_line(&bank, 1_000).0,
        "2 accounts. The bank bridge sent us to another address (bridge.example.test). Nothing was sent there. It has not worked yet"
    );
}

fn bank(name: &str, state: SyncState, last_sync_at: Option<i64>) -> BankConnection {
    BankConnection {
        id: name.into(),
        institution: name.into(),
        institutions: Vec::new(),
        state,
        last_sync_at,
        message: None,
        account_ids: vec!["acct".into()],
        requests_used: 0,
        requests_limit: 0,
        request_frees_at: None,
    }
}

fn request(state: SyncRequestState, retry_after_secs: Option<u32>) -> SyncRequest {
    SyncRequest {
        state,
        retry_after_secs,
    }
}

#[test]
fn sync_note_follows_the_banks_from_the_press_to_how_it_ended() {
    let idle = [bank("Meridian Bank", SyncState::Ok, Some(520))];
    let running = [bank("Meridian Bank", SyncState::Syncing, Some(520))];
    let done = [bank("Meridian Bank", SyncState::Ok, Some(1_000))];
    let syncing = SyncNote::Syncing;
    // Nothing was pressed and nothing runs: no line. A sync someone else started still shows.
    assert_eq!(sync_note(None, &idle, 0, 1_000), SyncNote::Quiet);
    assert_eq!(sync_note(None, &running, 0, 1_000), syncing);
    // Pressed: syncing at once, before the server has answered.
    assert_eq!(sync_note(Some(Asked::Sent), &idle, 0, 1_000), syncing);
    assert_eq!(syncing.words(), ("", false));
    // Refused: the line reads as before the press.
    assert_eq!(
        sync_note(Some(Asked::Refused), &idle, 0, 1_000),
        SyncNote::Quiet
    );
    // Answered before a bank reads as syncing: the looks still owed keep it syncing.
    let began = Asked::answered(request(SyncRequestState::Started, None), Some(520));
    assert_eq!(began, Asked::Began { before: Some(520) });
    assert_eq!(
        Asked::answered(request(SyncRequestState::Running, None), None),
        Asked::Began { before: None }
    );
    assert_eq!(sync_note(Some(began), &idle, 3, 1_000), syncing);
    assert_eq!(sync_note(Some(began), &running, 0, 1_000), syncing);
    // No bank syncs any more and a newer sync shows: the result, never a stale "started".
    let ended = sync_note(Some(began), &done, 2, 1_000);
    assert_eq!(ended, SyncNote::Ended("Synced just now".into(), false));
    assert_eq!(ended.words(), ("Synced just now", false));
    // The looks ran out with nothing new: it says what is true, the last sync that worked.
    assert_eq!(
        sync_note(Some(began), &idle, 0, 1_000),
        SyncNote::Ended("Synced 8 min ago".into(), false)
    );
}

#[test]
fn sync_note_names_a_bank_that_needs_someone_when_the_sync_ends() {
    let began = Some(Asked::Began { before: Some(520) });
    let ok = bank("Meridian Bank", SyncState::Ok, Some(1_000));
    let expired = bank("Harborview Savings", SyncState::NeedsReconnect, Some(10));
    let failed = bank("Larkspur Credit Union", SyncState::Failed, None);
    assert_eq!(
        sync_note(began, &[ok.clone(), expired.clone()], 0, 1_000),
        SyncNote::Ended(
            "Synced just now. Harborview Savings needs reconnecting.".into(),
            true
        )
    );
    assert_eq!(
        sync_note(began, std::slice::from_ref(&failed), 0, 1_000),
        SyncNote::Ended("Larkspur Credit Union could not sync.".into(), true)
    );
    assert_eq!(
        sync_note(began, &[ok, expired, failed], 0, 1_000),
        SyncNote::Ended("Synced just now. 2 banks need attention.".into(), true)
    );
    assert_eq!(sync_note(began, &[], 0, 1_000), SyncNote::Quiet);
}

#[test]
fn sync_note_a_wait_says_calmly_why_and_when_to_ask_again() {
    let waits = Asked::answered(request(SyncRequestState::Waiting, Some(900)), Some(520));
    assert_eq!(waits, Asked::Waits(Some(900)));
    let idle = [bank("Meridian Bank", SyncState::Ok, Some(520))];
    let note = sync_note(Some(waits), &idle, 0, 1_000);
    assert_eq!(
        note.words(),
        (
            "Your banks were checked a moment ago. You can sync again in 15 min.",
            false
        )
    );
    assert_eq!(
        sync_wait_words(None),
        "Your banks were checked a moment ago. You can sync again in a minute."
    );
    // Longer than an hour is the bank's daily ceiling, and says what is safe.
    assert_eq!(
        sync_wait_words(Some(10_800)),
        "Today's bank requests are used up. You can sync again in about 3 hours. Everything imported so far is safe."
    );
    assert_eq!(
        link_wait_words(Some(10_800)),
        "Your bank allows only a few requests a day. You can try again in about 3 hours."
    );
}

#[test]
fn wait_length_reads_as_a_person_would_say_it() {
    let length = |seconds| wait_length(Some(seconds));
    assert_eq!(wait_length(None), "a minute");
    assert_eq!(length(60), "a minute");
    assert_eq!(length(61), "2 min");
    assert_eq!(length(900), "15 min");
    assert_eq!(length(3_540), "59 min");
    assert_eq!(length(3_600), "about an hour");
    assert_eq!(length(5_340), "about an hour");
    assert_eq!(length(5_400), "about 2 hours");
    assert_eq!(length(10_800), "about 3 hours");
    assert_eq!(length(82_800), "about 23 hours");
}

#[test]
fn banks_a_refusal_is_calm_about_who_and_where_and_plain_about_the_token() {
    assert_eq!(
        bank_refusal(&BackendError::Forbidden),
        (
            "Only the budget's owner or an admin can manage banks.".to_owned(),
            false
        )
    );
    assert_eq!(
        bank_refusal(&BackendError::FeatureDisabled),
        ("Bank sync is off on this server.".to_owned(), false)
    );
    assert_eq!(
        bank_refusal(&BackendError::invalid("The setup token was used already")),
        ("The setup token was used already".to_owned(), true)
    );
    assert_eq!(
        bank_refusal(&BackendError::Unavailable(
            "The bridge did not answer".into()
        )),
        (
            "The bridge did not answer. Try again in a moment.".to_owned(),
            true
        )
    );
    assert!(bank_refusal(&BackendError::NotFound).1);
}

#[test]
fn a_refused_account_write_says_what_to_do() {
    let said = |error| account_refusal(error).to_string();
    assert_eq!(
        said(BackendError::Unavailable("Could not reach fgbudget".into())),
        "Could not reach fgbudget. Nothing was changed: try again in a moment."
    );
    assert_eq!(said(BackendError::invalid("Enter a name")), "Enter a name");
    assert!(said(BackendError::NotFound).contains("no longer there"));
    assert!(said(BackendError::Forbidden).contains("only read"));
    // `Write::on_conflict` says what a 409 means for the sheet; the app answers these two.
    let taken = BackendError::Conflict("An account has that name already".into());
    for kept in [
        taken,
        BackendError::Unauthenticated,
        BackendError::FeatureDisabled,
    ] {
        assert_eq!(account_refusal(kept.clone()), kept);
    }
}

#[test]
fn the_toasts_and_questions_count_and_name_what_they_are_about() {
    assert_eq!(linked_words(1), "Linked 1 account");
    assert_eq!(linked_words(2), "Linked 2 accounts");
    assert_eq!(reconciled_words(1, 0), "Reconciled 1 transaction");
    assert_eq!(reconciled_words(4, 0), "Reconciled 4 transactions");
    assert_eq!(
        reconciled_words(4, -750),
        "Reconciled, adjusted by \u{2212}7.50"
    );
    assert!(closing_words(0, false).contains("reopen"));
    assert!(closing_words(940_000, true).contains("reopen"));
    assert_eq!(
        closing_words(-940_000, false),
        "It still holds \u{2212}9,400.00 and there is no other open account to move it to."
    );
}

#[test]
fn the_empty_and_off_states_say_what_the_page_is_for() {
    assert!(empty_words(true, true).contains("connect a bank"));
    assert!(!empty_words(true, false).contains("bank"));
    assert!(!empty_words(false, true).contains("Add"));
    assert_eq!(
        BANKS_OFF,
        "Turned on, it brings in your bank's transactions by itself."
    );
}

#[test]
fn banks_the_plan_links_what_was_chosen_and_refuses_a_bad_day_or_a_double() {
    let rows = [
        offered("LARK-1", "Daily Checking", None),
        offered("LARK-2", "Rainy Day Savings", None),
        offered("LARK-3", "Travel Card", None),
        offered("LARK-4", "Old Checking", Some("acct")),
    ];
    let chosen = [
        choice(NEW, ""),
        choice("", "2026-10-01"),
        choice("acct-2", " 2026-10-01 "),
        choice("acct-2", ""),
    ];
    let steps = plan(&rows, &chosen).unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(
        (
            steps[0].index,
            steps[0].account_id.as_deref(),
            steps[0].sync_start
        ),
        (0, None, None)
    );
    assert_eq!(
        (
            steps[1].index,
            steps[1].external_id.as_str(),
            steps[1].account_id.as_deref()
        ),
        (2, "LARK-3", Some("acct-2"))
    );
    assert_eq!(steps[1].sync_start, Some("2026-10-01".parse().unwrap()));

    let bad_day = [choice(NEW, "next week")];
    assert_eq!(
        plan(&rows, &bad_day).unwrap_err(),
        "Enter the first day for Daily Checking as a date"
    );
    let double = [choice("acct-2", ""), choice("acct-2", "")];
    assert!(plan(&rows, &double).is_err());
    // Two new accounts are two accounts, not a double.
    assert_eq!(
        plan(&rows, &[choice(NEW, ""), choice(NEW, "")])
            .unwrap()
            .len(),
        2
    );
    assert!(plan(&rows, &[]).unwrap().is_empty());
}

#[test]
fn banks_the_picker_offers_only_open_accounts_no_bank_feeds() {
    let mut fed = account(SyncState::Ok);
    fed.id = "acct-fed".into();
    fed.sync.connection_id = Some("conn".into());
    let mut closed = account(SyncState::Manual);
    closed.id = "acct-closed".into();
    closed.closed = true;
    let manual = account(SyncState::Manual);
    let options = targets(&[fed, closed, manual.clone()]);
    let values: Vec<&str> = options.iter().map(|(value, _)| value.as_str()).collect();
    assert_eq!(values, ["", NEW, manual.id.as_str()]);
    assert_eq!(options[0].1, "Don't link");
    assert_eq!(options[1].1, "Create a new account");

    assert_eq!(guess_kind("Travel Card"), AccountKind::Credit);
    assert_eq!(guess_kind("Rainy Day Savings"), AccountKind::Savings);
    assert_eq!(guess_kind("Daily Checking"), AccountKind::Checking);
    let linked = offered("LARK-4", "Old Checking", Some("acct"));
    assert_eq!(feeds_line(&linked, &[manual]), "Feeds Checking from Aug 18");
    assert_eq!(feeds_line(&linked, &[]), "Feeds an account from Aug 18");
}

#[test]
fn banks_only_a_writer_who_may_manage_is_offered_the_bank_controls() {
    assert_eq!(bank_access(true, true), BankAccess::Manage);
    assert_eq!(bank_access(true, false), BankAccess::OwnerOnly);
    // A sign-in that may only read is offered nothing and told nothing, owner or not.
    assert_eq!(bank_access(false, true), BankAccess::ReadOnly);
    assert_eq!(bank_access(false, false), BankAccess::ReadOnly);
}

#[test]
fn banks_a_member_reads_who_manages_them_by_name_when_it_is_known() {
    assert_eq!(
        owner_only_words(Some("Sam"), true),
        "Sam, the budget's owner, manages the bank connections. You can still sync."
    );
    assert_eq!(
        owner_only_words(None, true),
        "The budget's owner manages the bank connections. You can still sync."
    );
    // With no bank connected there is nothing to sync, so it does not offer it.
    assert_eq!(
        owner_only_words(Some("Sam"), false),
        "Sam, the budget's owner, manages the bank connections."
    );
}

#[test]
fn accounts_row_names_the_institution_that_feeds_it_or_the_connection() {
    assert_eq!(fed_by(&account(SyncState::Manual)), None);
    assert_eq!(
        fed_by(&fed("a", "conn", Some("Meridian Bank"))).as_deref(),
        Some("Meridian Bank")
    );
    assert_eq!(fed_by(&fed("a", "conn", None)).as_deref(), Some(CONNECTION));
    assert_eq!(
        fed_by(&fed("a", "conn", Some(""))).as_deref(),
        Some(CONNECTION)
    );
}

#[test]
fn accounts_net_cash_counts_debts_and_leaves_investments_out() {
    let of = |id: &str, kind| {
        let mut account = account(SyncState::Manual);
        (account.id, account.kind) = (id.into(), kind);
        account
    };
    let all = [
        of("checking", AccountKind::Checking),
        of("savings", AccountKind::Savings),
        of("cash", AccountKind::Cash),
        of("card", AccountKind::Credit),
        of("loan", AccountKind::Loan),
        of("fund", AccountKind::Investment),
    ];
    let ids: Vec<String> = net_cash(&all)
        .into_iter()
        .map(|account| account.id)
        .collect();
    assert_eq!(ids, ["checking", "savings", "cash", "card", "loan"]);
}

/// A connection that used `used` of 20 requests today, the oldest leaving at `frees_at`.
fn counted(name: &str, used: u32, frees_at: Option<i64>) -> BankConnection {
    let mut connection = bank(name, SyncState::Ok, Some(520));
    (connection.requests_used, connection.requests_limit) = (used, 20);
    connection.request_frees_at = frees_at;
    connection
}

#[test]
fn banks_a_connection_says_how_many_of_todays_requests_are_left() {
    let now = 10_000;
    let line = |used, frees_at| requests_line(&counted("conn", used, frees_at), now);
    assert_eq!(
        line(4, Some(now + 9 * 3_600)),
        Some(("16 of 20 bank requests left today".to_owned(), false))
    );
    // Few left: when the next comes back, in the warning colour.
    assert_eq!(
        line(18, Some(now + 2 * 3_600)),
        Some((
            "2 of 20 bank requests left today. One more in about 2 hours".to_owned(),
            true
        ))
    );
    assert_eq!(
        line(20, Some(now + 600)),
        Some((
            "No bank requests left today. One comes back in 10 min".to_owned(),
            true
        ))
    );
    // A time already past says nothing about when.
    assert_eq!(
        line(17, Some(now - 60)),
        Some(("3 of 20 bank requests left today".to_owned(), true))
    );
    // An older server does not count, and a connection waiting for a sign-in asks nothing.
    assert_eq!(requests_line(&bank("conn", SyncState::Ok, None), now), None);
    let mut expired = counted("conn", 4, None);
    expired.state = SyncState::NeedsReconnect;
    assert_eq!(requests_line(&expired, now), None);
}

#[test]
fn sync_note_warns_before_a_sync_would_use_the_last_requests() {
    let now = 10_000;
    let quiet = sync_note(None, &[counted("Meridian Bank", 4, None)], 0, now);
    assert_eq!(quiet, SyncNote::Quiet);
    let one = [counted("Meridian Bank", 19, Some(now + 3 * 3_600))];
    let note = sync_note(None, &one, 0, now);
    assert_eq!(note.words(), ("Only 1 bank request left today.", true));
    // With several banks, the one closest to its limit is named.
    let two = [
        counted("Meridian Bank", 18, None),
        counted("Harborview Savings", 20, Some(now + 3 * 3_600)),
    ];
    assert_eq!(
        nearly_spent_words(&two, now).as_deref(),
        Some("No bank requests left today for Harborview Savings. More in about 3 hours.")
    );
    // A sync that ended says how it went instead.
    let ended = sync_note(Some(Asked::Began { before: Some(1) }), &one, 0, now);
    assert_eq!(ended, SyncNote::Ended("Synced 2 hours ago".into(), false));
}

#[test]
fn switching_budgets_stops_a_bank_batch_before_its_next_write() {
    use fgbudget_webui_model::{AccountApi, BudgetApi, BudgetInput, SessionApi};
    use fgbudget_webui_model_fixture::FixtureBackend;
    use std::cell::Cell;
    use std::task::{Context, Poll, Waker};

    fn now<F: Future>(work: F) -> F::Output {
        let Poll::Ready(result) =
            std::pin::pin!(work).poll(&mut Context::from_waker(Waker::noop()))
        else {
            panic!("fixture request did not finish");
        };
        result
    }

    let bank = FixtureBackend::default();
    let original = now(bank.session()).unwrap().budget.unwrap();
    let other = now(bank.create_budget(BudgetInput {
        name: "Other ledger".into(),
    }))
    .unwrap();
    let name = "Link scope test";
    for switch_at in [1, 2] {
        bank.open_budget(&original.id);
        let sequence = Cell::new(0);
        let current = || {
            sequence.set(sequence.get() + 1);
            if sequence.get() == switch_at {
                bank.open_budget(&other.id);
                false
            } else {
                true
            }
        };
        let step = crate::plan::LinkStep {
            index: 0,
            external_id: "provider-row".into(),
            name: name.into(),
            account_id: None,
            sync_start: None,
        };
        let unlinked = now(crate::plan::apply(&bank, "bank", step, current)).unwrap_err();
        assert!(matches!(unlinked.error, BackendError::Conflict(_)));
        // An account made before the link failed is named, so a retry links it, not another.
        assert_eq!(unlinked.made.is_some(), switch_at == 2);
        assert_eq!(now(bank.session()).unwrap().budget.unwrap().id, other.id);
        assert!(now(bank.accounts()).unwrap().iter().all(|a| a.name != name));
        bank.open_budget(&original.id);
        assert_eq!(
            now(bank.accounts()).unwrap().iter().any(|a| a.name == name),
            switch_at == 2
        );
    }
}

fn returned(posted: u32, pending: u32, days: Option<(&str, &str)>) -> BankRangeReturned {
    BankRangeReturned {
        account_id: "acct".into(),
        reported: true,
        posted,
        pending,
        oldest: days.map(|(oldest, _)| oldest.parse().unwrap()),
        newest: days.map(|(_, newest)| newest.parse().unwrap()),
    }
}

#[test]
fn a_range_starts_as_the_week_to_today_and_says_when_it_ends_before_it_starts() {
    let today: Date = "2026-11-16".parse().unwrap();
    let week = ("2026-11-09".to_owned(), "2026-11-16".to_owned());
    assert_eq!(default_span(today), week);
    let days = |from: &str, to: &str| (from.parse().unwrap(), to.parse().unwrap());
    let whole = span("2026-11-15", "2026-11-18");
    assert_eq!(whole, Ok(Some(days("2026-11-15", "2026-11-18"))));
    assert_eq!(
        span("2026-11-16", "2026-11-16"),
        Ok(Some(days("2026-11-16", "2026-11-16")))
    );
    assert_eq!(
        span("2026-11-18", "2026-11-15"),
        Err("This is before the start.")
    );
    // A field still being typed is not a mistake yet, and nothing is asked with it.
    assert_eq!(span("", "2026-11-15"), Ok(None));
    assert_eq!(span("2026-11-15", "2026-11"), Ok(None));
    assert_eq!(
        (RangeTool::Sync.action(), RangeTool::Export.title()),
        ("Sync", "Export range")
    );
}

#[test]
fn a_range_result_says_what_the_bank_returned_and_what_the_import_did() {
    let whole = returned(3, 1, Some(("2026-03-05", "2026-03-07")));
    assert_eq!(
        returned_words(&whole),
        "3 posted and 1 pending, Mar 5 to Mar 7"
    );
    let one_day = returned(2, 0, Some(("2026-03-05", "2026-03-05")));
    assert_eq!(returned_words(&one_day), "2 posted, all on Mar 5");
    assert_eq!(returned_words(&returned(0, 0, None)), "0 posted");
    let silent = BankRangeReturned {
        reported: false,
        ..returned(0, 0, None)
    };
    assert_eq!(
        returned_words(&silent),
        "The bank did not report this account."
    );

    let mut account = BankRangeAccount {
        returned: whole,
        added: 1,
        updated: 0,
        unchanged: 2,
        skipped: 0,
        skipped_reasons: Vec::new(),
        imported: true,
    };
    assert_eq!(
        imported_words(&account),
        "1 added, 0 updated, 2 unchanged, 0 skipped"
    );
    let skip = |reason: &str, count| BankSkip {
        reason: reason.into(),
        count,
    };
    account.skipped = 3;
    account.skipped_reasons = vec![skip("pending", 1), skip("before_start", 2)];
    assert_eq!(
        imported_words(&account),
        "1 added, 0 updated, 2 unchanged, 3 skipped (1 not posted yet, 2 before the link's start)"
    );
    // A reason a newer server names reads as it was sent.
    assert_eq!(reason_words("held_back"), "held_back");
    assert_eq!(duplicates_words(0), None);
    assert_eq!(
        duplicates_words(1).as_deref(),
        Some("1 possible duplicate is in the inbox.")
    );
    assert_eq!(
        duplicates_words(4).as_deref(),
        Some("4 possible duplicates are in the inbox.")
    );
    assert_eq!(name_of(&[account_named("Checking")], "acct"), "Checking");
    assert_eq!(name_of(&[], "acct"), "An account");
}

fn account_named(name: &str) -> Account {
    Account {
        name: name.into(),
        ..account(SyncState::Ok)
    }
}

#[test]
fn a_csv_is_a_download_address_with_everything_but_plain_characters_escaped() {
    assert_eq!(
        csv_href("a_id,b-1\r\n'=1+1,\"x y\"\r\n"),
        "data:text/csv;charset=utf-8,a_id%2Cb-1%0D%0A%27%3D1%2B1%2C%22x%20y%22%0D%0A"
    );
    assert_eq!(csv_href("é"), "data:text/csv;charset=utf-8,%C3%A9");
}
