use std::future::Future;
use std::task::{Context, Poll, Waker};

use crate::FixtureBackend;

use fgbudget_webui_model::{
    AccountApi, AccountPatch, ApiKeyInput, BackendError, BudgetApi, BudgetInput, BudgetMonth,
    CategoryApi, CloseAccountInput, Date, HoldInput, InboxApi, InboxKind, LogApi, LogFilter,
    LogLevel, MergePayeesInput, Month, MonthApi, MonthCategoryPatch, MoveMoney, NoticeApi, PageApi,
    PageRequest, PayeeApi, ReportApi, Resolution, RuleApi, SessionApi, SettingsApi, SplitInput,
    TransactionApi, TransactionInput, TransactionQuery,
};

mod bridge;
mod bulk;
mod categories;
mod links;
mod mail;
mod merges;
mod pages;
mod proposals;
mod recurring;
mod reference;
mod scenarios;
mod suggest;

/// The fixture never waits, so one poll finishes any of its calls.
fn now<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
    }
}

fn november() -> Month {
    "2026-11".parse().unwrap()
}

fn everything() -> u32 {
    1_000
}

fn expense(category: Option<&str>, amount: i64) -> TransactionInput {
    TransactionInput {
        date: "2026-11-16".parse().unwrap(),
        account_id: "acct-credit".into(),
        payee_name: "Fernhill Market".into(),
        category_id: category.map(Into::into),
        amount,
        notes: String::new(),
        cleared: false,
        transfer_account_id: None,
        splits: Vec::new(),
    }
}

#[test]
fn the_month_adds_up_as_the_design_shows_it() {
    let backend = FixtureBackend::default();
    let month = now(backend.budget_month(november())).unwrap();
    let summary = month.summary;
    assert_eq!(summary.total_income, 600_000);
    assert_eq!(summary.total_budgeted, -558_000);
    // What the groups spent, and beside it what no category holds yet.
    let filed: i64 = month.groups.iter().map(|group| group.spent).sum();
    assert_eq!(filed, -405_100);
    let unfiled = &month.uncategorized;
    assert!(unfiled.pseudo && unfiled.is_shown());
    assert!(unfiled.spent <= -33_500, "{unfiled:?}");
    assert_eq!(summary.total_spent, filed + unfiled.spent);
    assert_eq!(summary.to_budget, 42_000);
    assert_eq!(summary.last_month_overspent, 0);
    let dining = month.category("cat-dining").unwrap();
    assert_eq!(
        (dining.budgeted, dining.spent, dining.balance),
        (25_000, -31_000, -6_000)
    );
    assert!(dining.is_overspent());
    let goal = month.goal.as_ref().unwrap();
    assert_eq!(
        (goal.saved, goal.target, goal.percent()),
        (75_000, 100_000, 75)
    );
    assert!(!month.is_with_cents());
    let names: Vec<&str> = month
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(names, ["Bills", "Everyday", "Fun", "Savings"]);
    assert_eq!(month.groups[1].overspent_count(), 1);
}

#[test]
fn accounts_hold_the_balances_the_design_shows() {
    let backend = FixtureBackend::default();
    let accounts = now(backend.accounts()).unwrap();
    let balance = |name: &str| {
        accounts
            .iter()
            .find(|account| account.name == name)
            .unwrap()
            .balance
    };
    assert_eq!(balance("Checking"), 294_000);
    assert_eq!(balance("Credit card"), -111_200);
    assert_eq!(balance("Savings"), 655_000);
    assert_eq!(balance("Retirement"), 4_820_000);
    assert_eq!(balance("Car loan"), -940_000);
    let checking = &accounts[0];
    assert_eq!((checking.uncleared_count, checking.pending_count), (2, 0));
    assert!(accounts[2].is_reconnect_needed());
}

#[test]
fn budgeting_and_covering_move_the_figures() {
    let backend = FixtureBackend::default();
    let patch = MonthCategoryPatch {
        budgeted: Some(95_000),
        carryover: None,
    };
    now(backend.update_month_category(november(), "cat-groceries", patch)).unwrap();
    let month = now(backend.budget_month(november())).unwrap();
    assert_eq!(month.summary.to_budget, 37_000);
    assert_eq!(month.category("cat-groceries").unwrap().balance, 31_000);

    let cover = MoveMoney {
        from_category_id: Some("cat-groceries".into()),
        to_category_id: Some("cat-dining".into()),
        amount: 6_000,
    };
    now(backend.move_money(november(), cover)).unwrap();
    let month = now(backend.budget_month(november())).unwrap();
    assert_eq!(month.category("cat-dining").unwrap().balance, 0);
    assert_eq!(month.summary.to_budget, 37_000);

    let negative = MonthCategoryPatch {
        budgeted: Some(-1),
        carryover: None,
    };
    assert!(matches!(
        now(backend.update_month_category(november(), "cat-groceries", negative)),
        Err(BackendError::Invalid(_))
    ));
    let nowhere = MonthCategoryPatch {
        budgeted: Some(1),
        carryover: None,
    };
    assert!(now(backend.update_month_category(november(), "cat-missing", nowhere)).is_err());
}

#[test]
fn carryover_keeps_an_overspend_in_its_category() {
    let backend = FixtureBackend::default();
    let december = november().next();
    let before = now(backend.budget_month(december)).unwrap();
    assert_eq!(before.summary.last_month_overspent, -6_000);
    assert_eq!(before.category("cat-dining").unwrap().balance, 0);
    let patch = MonthCategoryPatch {
        budgeted: None,
        carryover: Some(true),
    };
    now(backend.update_month_category(november(), "cat-dining", patch)).unwrap();
    let after = now(backend.budget_month(december)).unwrap();
    assert_eq!(after.summary.last_month_overspent, 0);
    assert_eq!(after.category("cat-dining").unwrap().balance, -6_000);
}

#[test]
fn a_new_transaction_is_listed_first_and_counted() {
    let backend = FixtureBackend::default();
    let made = now(backend.create_transaction(expense(Some("cat-groceries"), -4_250))).unwrap();
    assert_eq!(
        (made.payee_name.as_str(), made.category_name.as_deref()),
        ("Fernhill Market", Some("Groceries"))
    );
    let month = now(backend.budget_month(november())).unwrap();
    assert_eq!(month.category("cat-groceries").unwrap().spent, -68_250);
    assert!(month.is_with_cents());
    now(backend.delete_transaction(&made.id)).unwrap();
    assert_eq!(
        now(backend.delete_transaction(&made.id)),
        Err(BackendError::NotFound)
    );
}

#[test]
fn a_split_is_refused_unless_it_sums_exactly() {
    let backend = FixtureBackend::default();
    let part = |category: &str, amount| SplitInput {
        category_id: Some(category.into()),
        amount,
        notes: String::new(),
    };
    let mut input = expense(None, -9_600);
    input.splits = vec![
        part("cat-pets", -4_000),
        part("cat-household", -1_600),
        part("cat-hobbies", -3_999),
    ];
    assert!(matches!(
        now(backend.create_transaction(input.clone())),
        Err(BackendError::Invalid(_))
    ));
    input.splits[2].amount = -4_000;
    let made = now(backend.create_transaction(input)).unwrap();
    assert_eq!(made.splits.len(), 3);
    assert!(!made.needs_category);
    let month = now(backend.budget_month(november())).unwrap();
    assert_eq!(month.category("cat-pets").unwrap().spent, -12_000);
}

#[test]
fn a_transfer_has_two_sides_that_live_and_die_together() {
    let backend = FixtureBackend::default();
    let mut input = expense(None, -10_000);
    input.account_id = "acct-checking".into();
    input.transfer_account_id = Some("acct-savings".into());
    let made = now(backend.create_transaction(input)).unwrap();
    assert_eq!(made.payee_name, "Transfer to Savings");
    let balance = |name: &str| {
        now(backend.accounts())
            .unwrap()
            .into_iter()
            .find(|a| a.name == name)
            .unwrap()
            .balance
    };
    assert_eq!(
        (balance("Checking"), balance("Savings")),
        (284_000, 665_000)
    );
    now(backend.delete_transaction(&made.id)).unwrap();
    assert_eq!(
        (balance("Checking"), balance("Savings")),
        (294_000, 655_000)
    );
}

#[test]
fn filters_narrow_the_list() {
    let backend = FixtureBackend::default();
    let count = |query: TransactionQuery| {
        now(backend.transactions(query, everything()))
            .unwrap()
            .items
            .len()
    };
    let all = count(TransactionQuery::default());
    let credit = count(TransactionQuery {
        account_id: Some("acct-credit".into()),
        ..Default::default()
    });
    assert!(credit > 0 && credit < all);
    assert_eq!(
        count(TransactionQuery {
            uncategorized: true,
            ..Default::default()
        }),
        10
    );
    assert_eq!(
        count(TransactionQuery {
            search: "  FERNHILL ".into(),
            from: Some(Date::clamped(2026, 11, 1)),
            ..Default::default()
        }),
        3
    );
    assert_eq!(
        count(TransactionQuery {
            search: "84.5".into(),
            ..Default::default()
        }),
        1
    );
    assert_eq!(
        count(TransactionQuery {
            uncleared: true,
            account_id: Some("acct-checking".into()),
            ..Default::default()
        }),
        2
    );
    let november_only = TransactionQuery {
        from: Some(Date::clamped(2026, 11, 1)),
        to: Some(Date::clamped(2026, 11, 30)),
        ..Default::default()
    };
    assert_eq!(count(november_only), 43);
    let page = now(backend.transactions(TransactionQuery::default(), 5)).unwrap();
    assert_eq!((page.items.len(), page.has_more), (5, true));
    assert_eq!(page.items[0].payee_name, "Fernhill Market");
}

#[test]
fn an_accepted_suggestion_leaves_the_inbox_and_always_makes_a_rule() {
    let backend = FixtureBackend::default();
    let inbox = now(backend.inbox()).unwrap();
    assert_eq!(
        (
            inbox.counts.total,
            inbox.counts.categorize,
            inbox.counts.receipts,
            inbox.counts.duplicates
        ),
        (7, 4, 2, 1)
    );
    let first = &inbox.items[0];
    let suggestion = first.sure_suggestion().unwrap().clone();
    let existing: std::collections::HashSet<_> = now(backend.rules())
        .unwrap()
        .into_iter()
        .map(|r| r.id)
        .collect();
    let answer = Resolution::Categorize {
        category_id: suggestion.category_id,
        always: true,
    };
    now(backend.resolve_inbox(&first.id, answer)).unwrap();
    assert_eq!(now(backend.inbox_counts()).unwrap().total, 6);
    let made = now(backend.rules()).unwrap();
    assert_eq!(made.len(), existing.len() + 1);
    let mut added = made.iter().filter(|rule| !existing.contains(&rule.id));
    let rule = added.next().expect("the new rule");
    assert!(added.next().is_none());
    assert_eq!(rule.summary, "Payee is Harbor Hardware");
    assert_eq!(rule.outcome, "Set category Household");
    // The wrong kind of answer is refused and changes nothing.
    let receipt = now(backend.inbox())
        .unwrap()
        .items
        .into_iter()
        .find(|item| matches!(item.kind, InboxKind::Receipt { .. }))
        .unwrap();
    assert!(now(backend.resolve_inbox(&receipt.id, Resolution::Merge)).is_err());
    assert_eq!(
        now(backend.accept_suggestions(vec!["inbox-5".into(), "inbox-4".into(), receipt.id]))
            .unwrap()
            .accepted,
        2
    );
}

#[test]
fn merging_a_duplicate_keeps_one_transaction_with_the_entered_category() {
    let backend = FixtureBackend::default();
    let saffron = || {
        let query = TransactionQuery {
            search: "Saffron".into(),
            from: Some(Date::clamped(2026, 11, 1)),
            ..Default::default()
        };
        now(backend.transactions(query, everything()))
            .unwrap()
            .items
    };
    assert_eq!(saffron().len(), 2);
    now(backend.resolve_inbox("inbox-3", Resolution::Merge)).unwrap();
    let left = saffron();
    assert_eq!(left.len(), 1);
    assert_eq!(
        (left[0].category_name.as_deref(), left[0].cleared),
        (Some("Dining out"), true)
    );
}

#[test]
fn a_key_is_minted_listed_and_revoked() {
    let backend = FixtureBackend::default();
    let made = now(backend.create_api_key(ApiKeyInput {
        name: " Laptop ".into(),
        read_only: true,
    }))
    .unwrap();
    assert!(made.secret.starts_with("fgb_") && made.secret.len() == 44);
    assert!(made.secret.starts_with(&made.key.prefix));
    assert_eq!(
        (made.key.name.as_str(), made.key.read_only),
        ("Laptop", true)
    );
    assert_eq!(now(backend.api_keys()).unwrap().len(), 3);
    now(backend.revoke_api_key(made.key.id)).unwrap();
    assert_eq!(
        now(backend.revoke_api_key(made.key.id)),
        Err(BackendError::NotFound)
    );
    assert!(
        now(backend.create_api_key(ApiKeyInput {
            name: " ".into(),
            read_only: true
        }))
        .is_err()
    );
}

#[test]
fn nothing_answers_once_signed_out() {
    let backend = FixtureBackend::default();
    now(backend.sign_out()).unwrap();
    assert_eq!(now(backend.session()), Err(BackendError::Unauthenticated));
    assert_eq!(now(backend.accounts()), Err(BackendError::Unauthenticated));
    assert_eq!(now(backend.start_sign_in()).unwrap().authorization_url, "/");
}

#[test]
fn signed_out_and_empty_scenarios_start_in_their_expected_states() {
    let signed_out = FixtureBackend::signed_out();
    assert_eq!(
        now(signed_out.session()),
        Err(BackendError::Unauthenticated)
    );

    let empty = FixtureBackend::empty();
    assert!(now(empty.session()).unwrap().budget.is_some());
    assert!(now(empty.accounts()).unwrap().is_empty());
}

#[test]
fn the_report_covers_the_months_asked_for() {
    let backend = FixtureBackend::default();
    let report = now(backend.spending_report(november().plus(-5), november())).unwrap();
    assert_eq!(report.months.len(), 6);
    let unfiled = report.uncategorized().unwrap();
    assert_eq!(unfiled.group_name, "");
    let last = report.plan.last().unwrap().spent;
    assert_eq!(last, 405_100 + unfiled.spent.last().unwrap());
    // Every series, the pseudo one included, adds up to what the plan says was spent.
    let listed: i64 = report.categories.iter().map(|series| series.spent[5]).sum();
    assert_eq!(listed, last);
    assert_eq!(report.categories[0].category_name, "Rent");
    assert!(
        report
            .categories
            .iter()
            .all(|series| series.spent.len() == 6)
    );
    assert!(now(backend.spending_report(november(), november().previous())).is_err());
}

#[test]
fn a_hold_leaves_this_months_to_budget_for_the_next() {
    let backend = FixtureBackend::default();
    let to_budget = |month: Month| now(backend.budget_month(month)).unwrap().summary.to_budget;
    assert_eq!(to_budget(november()), 42_000);
    let before_december = to_budget(november().next());
    now(backend.hold_for_next_month(november(), HoldInput { amount: 30_000 })).unwrap();
    let held = now(backend.budget_month(november())).unwrap().summary;
    assert_eq!((held.to_budget, held.for_next_month), (12_000, 30_000));
    assert_eq!(to_budget(november().next()), before_december);
    assert!(matches!(
        now(backend.hold_for_next_month(november(), HoldInput { amount: 42_001 })),
        Err(BackendError::Invalid(_))
    ));
    now(backend.reset_hold(november())).unwrap();
    assert_eq!(to_budget(november()), 42_000);
}

#[test]
fn a_deleted_category_hands_its_transactions_to_the_one_named() {
    let backend = FixtureBackend::default();
    let in_category = |id: &str| {
        let query = TransactionQuery {
            category_id: Some(id.into()),
            ..Default::default()
        };
        now(backend.transactions(query, everything()))
            .unwrap()
            .items
            .len()
    };
    let (dining, groceries) = (in_category("cat-dining"), in_category("cat-groceries"));
    assert!(dining > 0);
    assert!(matches!(
        now(backend.delete_category("cat-dining", Some("cat-income"))),
        Err(BackendError::Invalid(_))
    ));
    now(backend.delete_category("cat-dining", Some("cat-groceries"))).unwrap();
    assert_eq!(in_category("cat-groceries"), dining + groceries);
    let month = now(backend.budget_month(november())).unwrap();
    assert!(month.category("cat-dining").is_none());
    let rules = now(backend.rules()).unwrap();
    assert!(rules.iter().all(|rule| !rule.outcome.contains("Dining")));

    // A group goes with its categories; one of its own cannot take their transactions.
    assert!(now(backend.delete_category_group("group-fun", Some("cat-hobbies"))).is_err());
    now(backend.delete_category_group("group-fun", Some("cat-groceries"))).unwrap();
    let groups = now(backend.category_groups()).unwrap();
    assert!(groups.iter().all(|group| group.id != "group-fun"));
    assert!(now(backend.delete_category_group("group-income", None)).is_err());
}

#[test]
fn an_account_is_renamed_closed_with_its_balance_moved_and_reopened() {
    let backend = FixtureBackend::default();
    let account = |id: &str| {
        let all = now(backend.accounts()).unwrap();
        all.into_iter().find(|account| account.id == id).unwrap()
    };
    let rename = AccountPatch {
        name: Some(" Joint savings ".into()),
        ..Default::default()
    };
    now(backend.update_account("acct-savings", rename)).unwrap();
    assert_eq!(account("acct-savings").name, "Joint savings");
    let taken = AccountPatch {
        name: Some("checking".into()),
        ..Default::default()
    };
    assert!(matches!(
        now(backend.update_account("acct-savings", taken)),
        Err(BackendError::Conflict(_))
    ));

    let (savings, checking) = (
        account("acct-savings").balance,
        account("acct-checking").balance,
    );
    assert!(matches!(
        now(backend.close_account("acct-savings", CloseAccountInput::default())),
        Err(BackendError::Conflict(_))
    ));
    let to_checking = CloseAccountInput {
        transfer_account_id: Some("acct-checking".into()),
    };
    now(backend.close_account("acct-savings", to_checking)).unwrap();
    let closed = account("acct-savings");
    assert_eq!((closed.closed, closed.balance), (true, 0));
    assert_eq!(account("acct-checking").balance, checking + savings);
    now(backend.reopen_account("acct-savings")).unwrap();
    assert!(!account("acct-savings").closed);
}

#[test]
fn merged_payees_become_one_with_every_transaction_and_rule() {
    let backend = FixtureBackend::default();
    let payee = |name: &str| {
        let all = now(backend.payees()).unwrap();
        all.into_iter().find(|payee| payee.name == name)
    };
    let (market, fuel) = (
        payee("Fernhill Market").unwrap(),
        payee("Northwind Fuel").unwrap(),
    );
    let merge = MergePayeesInput {
        payee_ids: vec![fuel.id.clone()],
    };
    now(backend.merge_payees(&market.id, merge)).unwrap();
    assert!(payee("Northwind Fuel").is_none());
    assert_eq!(
        payee("Fernhill Market").unwrap().transaction_count,
        market.transaction_count + fuel.transaction_count
    );
    let rules = now(backend.rules()).unwrap();
    assert!(rules.iter().all(|rule| !rule.summary.contains("Northwind")));
    let itself = MergePayeesInput {
        payee_ids: vec![market.id.clone()],
    };
    assert!(now(backend.merge_payees(&market.id, itself)).is_err());
}

#[test]
fn a_new_budget_is_empty_until_opened_and_filled() {
    let backend = FixtureBackend::without_budget();
    assert_eq!(now(backend.session()).unwrap().budget, None);
    assert!(matches!(
        now(backend.accounts()),
        Err(BackendError::Conflict(_))
    ));
    let made = now(backend.create_budget(BudgetInput {
        name: " Home ".into(),
    }))
    .unwrap();
    assert_eq!(made.name, "Home");
    backend.open_budget(&made.id);
    assert_eq!(now(backend.session()).unwrap().budget, Some(made));
    assert!(now(backend.accounts()).unwrap().is_empty());
    assert_eq!(now(backend.budgets()).unwrap().len(), 1);

    let two = FixtureBackend::default();
    two.open_budget("budget-cabin");
    assert!(now(two.accounts()).unwrap().is_empty());
    two.open_budget("budget-home");
    assert_eq!(now(two.accounts()).unwrap().len(), 5);
}

#[test]
fn a_read_only_sign_in_sees_everything_and_changes_nothing() {
    let backend = FixtureBackend::read_only();
    assert!(!now(backend.session()).unwrap().can_write);
    assert_eq!(now(backend.accounts()).unwrap().len(), 5);
    assert_eq!(
        now(backend.delete_payee("payee-1")),
        Err(BackendError::Forbidden)
    );
    let named = BudgetInput {
        name: "Cabin two".into(),
    };
    assert_eq!(
        now(backend.create_budget(named)),
        Err(BackendError::Forbidden)
    );
}

#[test]
fn the_notices_feed_counts_what_is_unread_and_forgets_what_is_dismissed() {
    let backend = FixtureBackend::default();
    assert_eq!(now(backend.unread_notices()).unwrap().unread, 2);
    let feed = now(backend.notices(false, 2)).unwrap();
    assert_eq!((feed.items.len(), feed.has_more), (2, true));
    let first = feed.items[0].id;
    now(backend.mark_notice_read(first)).unwrap();
    assert_eq!(now(backend.unread_notices()).unwrap().unread, 1);
    let unread = now(backend.notices(true, 10)).unwrap();
    assert_eq!(unread.items.len(), 1);
    now(backend.dismiss_notice(unread.items[0].id)).unwrap();
    assert_eq!(now(backend.unread_notices()).unwrap().unread, 0);
    assert_eq!(
        now(backend.dismiss_notice(999)),
        Err(BackendError::NotFound)
    );
    let reader = FixtureBackend::read_only();
    assert_eq!(
        now(reader.mark_notice_read(first)),
        Err(BackendError::Forbidden)
    );
}

#[test]
fn the_log_is_newest_first_and_narrows_by_level_text_and_request() {
    let backend = FixtureBackend::default();
    let all = now(backend.logs(LogFilter::default(), 100)).unwrap();
    assert!(all.items.windows(2).all(|pair| pair[0].seq > pair[1].seq));
    let warnings = LogFilter {
        level: Some(LogLevel::Warn),
        ..LogFilter::default()
    };
    assert_eq!(now(backend.logs(warnings, 100)).unwrap().items.len(), 3);
    let slow = LogFilter {
        text: "SLOW".into(),
        request_id: "req-9d0e".into(),
        ..LogFilter::default()
    };
    assert_eq!(now(backend.logs(slow, 100)).unwrap().items.len(), 2);
}

#[test]
fn the_log_reads_oldest_first_and_inside_a_range_of_time() {
    let backend = FixtureBackend::default();
    let all = now(backend.logs(LogFilter::default(), 500)).unwrap().items;
    let oldest = LogFilter {
        oldest_first: true,
        ..LogFilter::default()
    };
    let turned = now(backend.logs(oldest.clone(), 500)).unwrap().items;
    assert!(turned.windows(2).all(|pair| pair[0].seq < pair[1].seq));
    let paged = now(backend.logs_page(oldest, PageRequest::first(2))).unwrap();
    assert_eq!(paged.items[..], turned[..2]);
    // Both ends are inclusive: the range from the third newest to the second newest holds two.
    let ranged = LogFilter {
        since_ms: Some(all[2].at_ms),
        until_ms: Some(all[1].at_ms),
        ..LogFilter::default()
    };
    assert_eq!(now(backend.logs(ranged, 500)).unwrap().items, all[1..3]);
}

#[test]
fn the_fixture_server_reports_its_jobs_and_never_turns_monitoring_on() {
    let backend = FixtureBackend::default();
    assert_eq!(now(backend.rum_config()).unwrap().rum, None);
    let status = now(backend.status()).unwrap();
    assert!(!status.rum_enabled);
    assert_eq!(status.jobs[0].last_ok, Some(false));
    assert!(now(backend.session()).unwrap().is_admin());
}

#[test]
fn the_fixture_person_may_manage_the_banks_of_every_budget() {
    let backend = FixtureBackend::default();
    assert!(now(backend.session()).unwrap().is_manager());
    let budgets = now(backend.budgets()).unwrap();
    assert!(budgets.iter().all(|budget| budget.can_manage));
    assert!(
        !now(FixtureBackend::without_budget().session())
            .unwrap()
            .is_manager()
    );
}

#[test]
fn settings_credentials_belong_to_the_person_even_without_an_open_budget() {
    let backend = FixtureBackend::without_budget();
    let grants = now(backend.mcp_grants()).unwrap();
    let grant = grants.first().unwrap();
    assert!(!grant.may_write);
    now(backend.revoke_mcp_grant(&grant.id)).unwrap();
    assert!(now(backend.mcp_grants()).unwrap().is_empty());
    let keys = now(backend.active_api_keys_page(PageRequest::first(1))).unwrap();
    let newest = keys.items[0].id;
    now(backend.revoke_api_key(newest)).unwrap();
    assert!(
        now(backend.api_keys())
            .unwrap()
            .iter()
            .all(|key| key.id != newest)
    );
    assert_eq!(
        now(backend.api_keys_page(PageRequest::first(1)))
            .unwrap()
            .items[0]
            .id,
        newest
    );
    let read = FixtureBackend::read_only();
    assert!(now(read.mcp_policy()).unwrap().enabled);
    assert_eq!(now(read.mcp_grants()), Err(BackendError::Forbidden));
    assert_eq!(
        now(read.revoke_mcp_grant(&grant.id)),
        Err(BackendError::Forbidden)
    );
}

#[test]
fn an_ignored_purchase_leaves_the_register_and_keeps_its_category_history_when_restored() {
    let backend = FixtureBackend::default();
    let row = now(backend.create_transaction(expense(Some("cat-dining"), -1234))).unwrap();
    let before = now(backend.budget_month(november()))
        .unwrap()
        .summary
        .total_spent;
    let purchase = &row.id;
    now(backend.ignore_transaction("budget-home", purchase)).unwrap();
    assert_eq!(
        now(backend.transaction(purchase)),
        Err(BackendError::NotFound)
    );
    let page = now(backend.ignored_transactions(PageRequest::first(1))).unwrap();
    assert_eq!(page.items[0].id, *purchase);
    assert_eq!(
        now(backend.budget_month(november()))
            .unwrap()
            .summary
            .total_spent,
        before + 1234
    );
    backend.open_budget("budget-cabin");
    assert!(
        now(backend.ignored_transactions(PageRequest::first(1)))
            .unwrap()
            .items
            .is_empty()
    );
    assert_eq!(
        now(backend.restore_transaction("budget-home", purchase)),
        Err(BackendError::NotFound)
    );
    backend.open_budget("budget-home");
    now(backend.restore_transaction("budget-home", purchase)).unwrap();
    assert_eq!(now(backend.transaction(purchase)).unwrap(), row);
    assert_eq!(
        now(backend.budget_month(november()))
            .unwrap()
            .summary
            .total_spent,
        before
    );
}

#[test]
fn spending_without_a_category_is_counted_until_it_is_filed() {
    let backend = FixtureBackend::default();
    let month = || now(backend.budget_month(november())).unwrap();
    let before = month();
    let row = now(backend.create_transaction(expense(None, -1234))).unwrap();
    let open = month();
    assert_eq!(open.uncategorized.spent, before.uncategorized.spent - 1234);
    assert_eq!(open.uncategorized.count, before.uncategorized.count + 1);
    assert_eq!(open.summary.total_spent, before.summary.total_spent - 1234);
    assert_eq!(open.summary.to_budget, before.summary.to_budget);
    assert!(open.is_with_cents());

    now(backend.update_transaction(&row.id, expense(Some("cat-dining"), -1234))).unwrap();
    let filed = month();
    assert_eq!(filed.uncategorized, before.uncategorized);
    assert_eq!(filed.summary.total_spent, open.summary.total_spent);
    let spent = |month: &BudgetMonth| month.category("cat-dining").unwrap().spent;
    assert_eq!(spent(&filed), spent(&before) - 1234);
}
