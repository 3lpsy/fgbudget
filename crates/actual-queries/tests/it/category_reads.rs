//! What the Categories page reads of a budget's transactions: how many each category has, who
//! its money went to, and what a filtered list adds up to without being read.

use fgbudget_actual_file::{Metadata, create};
use fgbudget_actual_queries as queries;
use fgbudget_sync_core::{Budget, Change};
use fgbudget_sync_values::Value;
use queries::{Date, Page, TransactionFilter, TransactionSummary};

const NODE: &str = "a1b2c3d4e5f60718";
const NOW: u64 = 1_795_000_000_000;
const ACCOUNT: &str = "acct-reads";
// The default budget's "Food" and "General".
const FOOD: &str = "541836f1-e756-4473-a5d0-6c1d3f06c7fa";
const GENERAL: &str = "af375fd4-d759-46b3-bffe-74a856151d57";
const MARKET: &str = "payee-market";
const CAFE: &str = "payee-cafe";

#[tokio::test]
async fn series_names_keep_repeated_pairs_and_missing_names_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let budget = ledger(dir.path()).await;
    let pairs = [
        (CAFE, ACCOUNT),
        ("missing", ACCOUNT),
        (MARKET, "missing"),
        (CAFE, ACCOUNT),
    ];
    let found = queries::series_names(budget.db(), &pairs).await.unwrap();
    let names: Vec<_> = found
        .iter()
        .map(|row| (row.payee.as_deref(), row.account.as_deref()))
        .collect();
    assert_eq!(
        names,
        [
            (Some("Lantern Cafe"), Some("Checking")),
            (None, Some("Checking")),
            (Some("Corner Market"), None),
            (Some("Lantern Cafe"), Some("Checking")),
        ]
    );
}

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

fn insert(table: &str, id: &str, columns: &[(&str, Value)]) -> Change {
    Change::Insert {
        table: table.to_owned(),
        id: id.to_owned(),
        columns: columns
            .iter()
            .map(|(column, value)| ((*column).to_owned(), value.clone()))
            .collect(),
    }
}

fn payee(id: &str, name: &str) -> [Change; 2] {
    [
        insert("payees", id, &[("name", text(name))]),
        insert("payee_mapping", id, &[("targetId", text(id))]),
    ]
}

/// One row of the ledger; `extra` makes it a split, a part or a deleted one.
fn row(
    id: &str,
    date: f64,
    amount: f64,
    category: Option<&str>,
    payee: Option<&str>,
    extra: &[(&str, Value)],
) -> Change {
    let mut columns = vec![
        ("acct", text(ACCOUNT)),
        ("date", Value::Number(date)),
        ("amount", Value::Number(amount)),
    ];
    columns.extend(category.map(|category| ("category", text(category))));
    columns.extend(payee.map(|payee| ("description", text(payee))));
    columns.extend(extra.iter().cloned());
    insert("transactions", id, &columns)
}

fn part(id: &str, amount: f64, category: &str) -> Change {
    let extra = [
        ("isChild", Value::Number(1.0)),
        ("parent_id", text("split")),
    ];
    row(
        id,
        20_261_112.0,
        amount,
        Some(category),
        Some(MARKET),
        &extra,
    )
}

async fn ledger(dir: &std::path::Path) -> Budget {
    let metadata = Metadata::new("invented-category-reads-1a", "Invented");
    let db = create(dir, &metadata).await.unwrap();
    let budget = Budget::open(db, NODE.parse().unwrap()).await.unwrap();
    let account = [
        ("name", text("Checking")),
        ("offbudget", Value::Number(0.0)),
    ];
    let mut changes = vec![insert("accounts", ACCOUNT, &account)];
    changes.extend(payee(MARKET, "Corner Market"));
    changes.extend(payee(CAFE, "Lantern Cafe"));
    let parent = [("isParent", Value::Number(1.0))];
    let deleted = [("tombstone", Value::Number(1.0))];
    changes.extend([
        row(
            "market-nov",
            20_261_103.0,
            -1200.0,
            Some(FOOD),
            Some(MARKET),
            &[],
        ),
        row(
            "cafe-nov",
            20_261_110.0,
            -800.0,
            Some(FOOD),
            Some(CAFE),
            &[],
        ),
        row(
            "market-oct",
            20_261_020.0,
            -500.0,
            Some(FOOD),
            Some(MARKET),
            &[],
        ),
        row("split", 20_261_112.0, -3000.0, None, Some(MARKET), &parent),
        part("split-a", -1000.0, FOOD),
        part("split-b", -1500.0, FOOD),
        part("split-c", -500.0, GENERAL),
        row(
            "gone",
            20_261_105.0,
            -999.0,
            Some(FOOD),
            Some(MARKET),
            &deleted,
        ),
        row("nobody", 20_261_106.0, -700.0, Some(GENERAL), None, &[]),
    ]);
    let emitted = budget.emit(&changes, NOW).await.unwrap();
    emitted.commit().await.unwrap();
    budget
}

fn date(text: &str) -> Date {
    text.parse().unwrap()
}

fn of_category(category: &str) -> TransactionFilter {
    TransactionFilter {
        category: Some(category.to_owned()),
        ..Default::default()
    }
}

#[tokio::test]
async fn category_reads_usage_counts_what_the_list_shows_a_split_once() {
    let dir = tempfile::tempdir().unwrap();
    let budget = ledger(dir.path()).await;
    let db = budget.db();
    let used = queries::category_usage(db, "2026-11".parse().unwrap())
        .await
        .unwrap();
    assert_eq!(used.len(), 2, "usage categories: {used:?}");
    let counts = |category: &str| (used[category].total, used[category].in_month);
    assert_eq!(counts(FOOD), (4, 3), "usage food");
    assert_eq!(counts(GENERAL), (2, 2), "usage general");
    let october = queries::category_usage(db, "2026-10".parse().unwrap())
        .await
        .unwrap();
    assert_eq!(october[FOOD].in_month, 1, "usage october");
    assert_eq!(october[GENERAL].in_month, 0, "usage october general");

    // The count is the list's own, whatever the list's rules are.
    let page = Page {
        limit: 500,
        after: None,
    };
    for category in [FOOD, GENERAL] {
        let listed = queries::transactions(db, &of_category(category), &page)
            .await
            .unwrap();
        let listed = listed.transactions.len() as i64;
        assert_eq!(used[category].total, listed, "usage against the list");
    }
}

#[tokio::test]
async fn category_reads_top_payees_add_up_rows_and_parts_largest_first() {
    let dir = tempfile::tempdir().unwrap();
    let budget = ledger(dir.path()).await;
    let db = budget.db();
    let shown = |found: Vec<queries::PayeeTotal>| -> Vec<(Option<String>, String, i64, i64)> {
        let rows = found.into_iter();
        rows.map(|p| (p.payee, p.name, p.count, p.amount)).collect()
    };
    let market = |count: i64, amount: i64| {
        (
            Some(MARKET.to_owned()),
            "Corner Market".to_owned(),
            count,
            amount,
        )
    };
    let cafe = (
        Some(CAFE.to_owned()),
        "Lantern Cafe".to_owned(),
        1_i64,
        -800_i64,
    );

    let all = queries::category_top_payees(db, FOOD, None, None, 10).await;
    assert_eq!(
        shown(all.unwrap()),
        [market(4, -4200), cafe.clone()],
        "top all"
    );
    let (from, to) = (Some(date("2026-11-01")), Some(date("2026-11-30")));
    let november = queries::category_top_payees(db, FOOD, from, to, 10).await;
    assert_eq!(
        shown(november.unwrap()),
        [market(3, -3700), cafe],
        "top november"
    );
    let general = queries::category_top_payees(db, GENERAL, None, None, 10).await;
    let nobody = (None, String::new(), 1_i64, -700_i64);
    assert_eq!(
        shown(general.unwrap()),
        [nobody.clone(), market(1, -500)],
        "top general"
    );
    let one = queries::category_top_payees(db, GENERAL, None, None, 1).await;
    assert_eq!(shown(one.unwrap()), [nobody], "top limit");

    let backwards = queries::category_top_payees(db, FOOD, to, from, 10).await;
    assert!(backwards.is_err(), "top backwards");
    for limit in [0, 101] {
        let refused = queries::category_top_payees(db, FOOD, None, None, limit).await;
        assert!(refused.is_err(), "top limit {limit}");
    }
}

#[tokio::test]
async fn category_reads_a_summary_counts_the_list_and_adds_only_matching_parts() {
    let dir = tempfile::tempdir().unwrap();
    let budget = ledger(dir.path()).await;
    let db = budget.db();
    let summary = |count, amount| TransactionSummary { count, amount };
    let everything = TransactionFilter::default();
    let cafe = TransactionFilter {
        payee: Some(CAFE.to_owned()),
        ..Default::default()
    };
    let market_general = TransactionFilter {
        payee: Some(MARKET.to_owned()),
        ..of_category(GENERAL)
    };
    let november_general = TransactionFilter {
        from: Some(date("2026-11-07")),
        ..of_category(GENERAL)
    };
    let cases = [
        ("everything", everything, summary(5, -6200)),
        ("food", of_category(FOOD), summary(4, -5000)),
        ("general", of_category(GENERAL), summary(2, -1200)),
        ("cafe", cafe, summary(1, -800)),
        ("market in general", market_general, summary(1, -500)),
        ("general late", november_general, summary(1, -500)),
    ];
    let page = Page {
        limit: 500,
        after: None,
    };
    for (name, filter, wanted) in cases {
        let found = queries::transaction_summary(db, &filter).await.unwrap();
        assert_eq!(found, wanted, "summary {name}");
        let listed = queries::transactions(db, &filter, &page).await.unwrap();
        let listed = listed.transactions.len() as i64;
        assert_eq!(found.count, listed, "summary {name} against the list");
    }
    let nothing = TransactionFilter {
        search: Some("no such words".to_owned()),
        ..of_category(FOOD)
    };
    let found = queries::transaction_summary(db, &nothing).await.unwrap();
    assert_eq!(found, summary(0, 0), "summary nothing");
}

// The default budget's "Usual Expenses", which holds Food and General, and its income group.
const USUAL: &str = "fc3825fd-b982-4b72-b768-5b30844cf832";
const INCOME_GROUP: &str = "2E1F5BDB-209B-43F9-AF2C-3CE28E380C00";

fn of_group(group: &str) -> TransactionFilter {
    TransactionFilter {
        category_group: Some(group.to_owned()),
        ..Default::default()
    }
}

#[tokio::test]
async fn category_reads_a_group_lists_what_its_categories_list_a_split_once() {
    let dir = tempfile::tempdir().unwrap();
    let budget = ledger(dir.path()).await;
    let db = budget.db();
    let summary = |count, amount| TransactionSummary { count, amount };
    let group_and_food = TransactionFilter {
        category: Some(FOOD.to_owned()),
        ..of_group(USUAL)
    };
    let group_and_cafe = TransactionFilter {
        payee: Some(CAFE.to_owned()),
        ..of_group(USUAL)
    };
    let late = TransactionFilter {
        from: Some(date("2026-11-07")),
        ..of_group(USUAL)
    };
    // Every row of the ledger is in one of the group's two categories; the split counts once.
    let cases = [
        ("the group", of_group(USUAL), summary(5, -6200)),
        ("the group and food", group_and_food, summary(4, -5000)),
        ("the group and a payee", group_and_cafe, summary(1, -800)),
        ("the group late", late, summary(2, -3800)),
        ("another group", of_group(INCOME_GROUP), summary(0, 0)),
        ("no such group", of_group("no-such-group"), summary(0, 0)),
    ];
    let page = Page {
        limit: 500,
        after: None,
    };
    for (name, filter, wanted) in cases {
        let found = queries::transaction_summary(db, &filter).await.unwrap();
        assert_eq!(found, wanted, "group summary {name}");
        let listed = queries::transactions(db, &filter, &page).await.unwrap();
        let listed = listed.transactions.len() as i64;
        assert_eq!(found.count, listed, "group summary {name} against the list");
    }
    let blank = queries::transaction_summary(db, &of_group("")).await;
    assert!(blank.is_err(), "group blank id");
    let blank = queries::transactions(db, &of_group(""), &page).await;
    assert!(blank.is_err(), "group blank id listed");
}

#[path = "category_reads/register.rs"]
mod register;
