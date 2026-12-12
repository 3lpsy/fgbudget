//! A person's edit of a declared row wins and is remembered: the next apply leaves a rename,
//! a move, a reorder, a hide and a delete as they are, and a declared value comes back only
//! when the declaration itself changes it.

use crate::support::{AMOUNTS, HOUSEHOLD, Server, category_id, declared, group_id, march, names};
use fgbudget_actual_queries::{
    Category, CategoryGroup, Page, TransactionFilter, budget_month, transaction, transactions,
};
use fgbudget_changes::{
    NewTransaction, add_transactions, create_category, delete_account, delete_category,
    delete_category_group, move_category, move_category_group, new_id, rename_account,
    rename_category, rename_category_group, set_category_group_hidden, set_category_hidden,
};
use fgbudget_declared::{Action, DeclaredError, Plan, restore};
use fgbudget_file_store::FileId;
use fgbudget_notices::{Source, codes, resolve};
use fgbudget_orm::declared_row::{self, Kind};
use fgbudget_orm::notice;
use fgbudget_queries::{account_kinds, save_declared_row};
use sea_orm::EntityTrait;

const MARCH: i64 = 202_603;
const INSURANCE: &str =
    "\n[[category_groups.categories]]\nkey = \"insurance\"\nname = \"Insurance\"\nhidden = true\n";
const RENT: &str = "[[category_groups.categories]]\nkey = \"rent\"\nname = \"Rent\"\n\n";

fn group(name: &str, categories: &[&str]) -> (String, Vec<String>) {
    let categories = categories.iter().map(|name| (*name).to_owned());
    (name.to_owned(), categories.collect())
}

/// What `HOUSEHOLD` holds once applied; the income group keeps a new file's two categories.
fn household_names() -> Vec<(String, Vec<String>)> {
    vec![
        group("Fixed", &["Rent", "Utilities", "Insurance"]),
        group("Food", &["Groceries"]),
        group("Income", &["Salary", "Income", "Starting Balances"]),
    ]
}

fn steps(plan: &Plan) -> Vec<String> {
    plan.steps().map(|(_, action)| action.to_string()).collect()
}

/// The declared rows a run left alone, as a plan prints them.
fn held(plan: &Plan) -> Vec<String> {
    plan.held().map(|(_, row)| row.to_string()).collect()
}

fn category<'a>(groups: &'a [CategoryGroup], name: &str) -> &'a Category {
    let mut all = groups.iter().flat_map(|group| &group.categories);
    all.find(|category| category.name == name).unwrap()
}

/// The record `declared_rows` holds for a key, if any.
async fn recorded(server: &Server, kind: Kind, key: &str) -> Option<declared_row::Model> {
    let rows = declared_row::Entity::find().all(&server.db).await.unwrap();
    let mut rows = rows.into_iter();
    rows.find(|row| row.kind == kind && row.key == key)
}

/// Every notice about held rows ever filed, and how many of them are still in the feed.
async fn held_notices(server: &Server) -> (Vec<notice::Model>, usize) {
    let all = notice::Entity::find().all(&server.db).await.unwrap();
    let code = codes::DECLARED_ROWS_HELD;
    let filed: Vec<notice::Model> = all.into_iter().filter(|row| row.code == code).collect();
    let open = filed.iter().filter(|row| row.dismissed_at.is_none());
    let open = open.count();
    (filed, open)
}

/// March's `total-budgeted` as a client shows it: negative, live expense categories only.
async fn total_budgeted(server: &Server) -> i64 {
    let file = server.file().await;
    let mut lease = server
        .registry
        .lock(&FileId::parse(&file.id).unwrap())
        .await;
    let budget = lease.budget(&file, march().millis).await.unwrap();
    let today = march().today;
    let month = today.budget_month().unwrap();
    let figures = budget_month(budget.db(), month, today).await.unwrap();
    figures.summary.total_budgeted
}

/// A March payment from Checking in a category; returns the transaction's id.
async fn spend(server: &Server, category: &str) -> String {
    let (accounts, _) = server.rows().await;
    let checking = accounts.iter().find(|account| account.name == "Checking");
    let id = new_id();
    let batch = [NewTransaction {
        schedule: None,
        id: id.clone(),
        account: checking.unwrap().id.clone(),
        date: "2026-03-03".parse().unwrap(),
        amount: -40_000,
        payee: None,
        category: Some(category.to_owned()),
        notes: None,
        cleared: false,
        imported_id: None,
        imported_payee: None,
        parts: Vec::new(),
    }];
    let now = march();
    server
        .edit(async |budget| add_transactions(budget.db(), now, &batch).await)
        .await;
    id
}

/// The category a client shows on a transaction: through the mapping, none when deleted.
async fn shown_category(server: &Server, id: &str) -> Option<String> {
    let file = server.file().await;
    let mut lease = server
        .registry
        .lock(&FileId::parse(&file.id).unwrap())
        .await;
    let budget = lease.budget(&file, march().millis).await.unwrap();
    let found = transaction(budget.db(), id).await.unwrap();
    found.unwrap().category
}

/// How many transactions a client lists under a category.
async fn listed_under(server: &Server, category: &str) -> usize {
    let file = server.file().await;
    let mut lease = server
        .registry
        .lock(&FileId::parse(&file.id).unwrap())
        .await;
    let budget = lease.budget(&file, march().millis).await.unwrap();
    let filter = TransactionFilter {
        category: Some(category.to_owned()),
        ..TransactionFilter::default()
    };
    let page = Page {
        limit: 50,
        after: None,
    };
    let listed = transactions(budget.db(), &filter, &page).await.unwrap();
    listed.transactions.len()
}

#[tokio::test]
async fn a_persons_rename_move_and_reorder_of_declared_categories_stay() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, None);
    server.apply(&declarations).await;
    let (_, before) = server.rows().await;
    let rent = category_id(&before, "Rent");
    let utilities = category_id(&before, "Utilities");
    let insurance = category_id(&before, "Insurance");
    let food = group_id(&before, "Food");
    let fixed = group_id(&before, "Fixed");

    // Rent gets another name, Utilities goes to Food and Insurance leads its group.
    server
        .edit(async |budget| rename_category(budget.db(), &rent, "Lodging").await)
        .await;
    server
        .edit(async |budget| move_category(budget.db(), &utilities, &food, None).await)
        .await;
    server
        .edit(async |budget| {
            move_category(budget.db(), &insurance, &fixed, Some(rent.as_str())).await
        })
        .await;
    let (_, edited) = server.rows().await;

    let applied = server.apply(&declarations).await;
    assert!(applied.is_empty(), "an edit was undone:\n{applied}");
    assert!(held(&applied).is_empty());
    let (_, after) = server.rows().await;
    assert_eq!(after, edited);
    assert_eq!(
        names(&after)[..2],
        [
            group("Fixed", &["Insurance", "Lodging"]),
            group("Food", &["Groceries", "Utilities"]),
        ]
    );
    // The key still stands for the row, and remembers the declared name it was given.
    let record = recorded(&server, Kind::Category, "rent").await.unwrap();
    assert_eq!(record.row_id, rent);
    assert_eq!(record.applied_name.as_deref(), Some("Rent"));
    assert!(server.apply(&declarations).await.is_empty());
}

#[tokio::test]
async fn a_persons_hide_and_show_of_declared_categories_stay() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, None);
    server.apply(&declarations).await;
    let (_, before) = server.rows().await;
    let rent = category_id(&before, "Rent");
    let insurance = category_id(&before, "Insurance");

    // Rent declares no `hidden`; Insurance declares `hidden = true`.
    server
        .edit(async |budget| set_category_hidden(budget.db(), &rent, true).await)
        .await;
    server
        .edit(async |budget| set_category_hidden(budget.db(), &insurance, false).await)
        .await;

    let applied = server.apply(&declarations).await;
    assert!(applied.is_empty(), "a visibility was undone:\n{applied}");
    let (_, after) = server.rows().await;
    assert!(category(&after, "Rent").hidden);
    assert!(!category(&after, "Insurance").hidden);
}

#[tokio::test]
async fn a_persons_rename_reorder_and_hide_of_a_declared_group_stay() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, None);
    server.apply(&declarations).await;
    let (_, before) = server.rows().await;
    let fixed = group_id(&before, "Fixed");
    let food = group_id(&before, "Food");

    server
        .edit(async |budget| rename_category_group(budget.db(), &food, "Eating").await)
        .await;
    server
        .edit(async |budget| move_category_group(budget.db(), &food, Some(fixed.as_str())).await)
        .await;
    server
        .edit(async |budget| set_category_group_hidden(budget.db(), &fixed, true).await)
        .await;

    let applied = server.apply(&declarations).await;
    assert!(applied.is_empty(), "a group edit was undone:\n{applied}");
    let shown = |groups: &[CategoryGroup]| -> Vec<String> {
        groups.iter().map(|group| group.name.clone()).collect()
    };
    let (_, after) = server.rows().await;
    assert_eq!(shown(&after), ["Eating", "Fixed", "Income"]);
    assert!(after[1].hidden);

    // The declaration renames the other group: that one value is applied, nothing else.
    let renamed = HOUSEHOLD.replace("name = \"Fixed\"", "name = \"Housing\"");
    let renamed = declared(&renamed, None);
    let applied = server.apply(&renamed).await;
    assert_eq!(steps(&applied), ["rename group fixed to \"Housing\""]);
    let (_, after) = server.rows().await;
    assert_eq!(shown(&after), ["Eating", "Housing", "Income"]);
    assert_eq!(group_id(&after, "Housing"), fixed);
    assert!(after[1].hidden);
    assert!(server.apply(&renamed).await.is_empty());
}

#[tokio::test]
async fn a_declared_value_that_changes_after_a_persons_edit_is_applied_again() {
    let server = Server::new().await;
    server.apply(&declared(HOUSEHOLD, None)).await;
    let (_, before) = server.rows().await;
    let rent = category_id(&before, "Rent");
    let insurance = category_id(&before, "Insurance");
    server
        .edit(async |budget| rename_category(budget.db(), &rent, "Lodging").await)
        .await;
    server
        .edit(async |budget| set_category_hidden(budget.db(), &rent, true).await)
        .await;
    server
        .edit(async |budget| rename_category(budget.db(), &insurance, "Cover").await)
        .await;
    assert!(server.apply(&declared(HOUSEHOLD, None)).await.is_empty());

    // The declared name of rent changes: the person's name gives way, the rest stays.
    let renamed = HOUSEHOLD.replace("name = \"Rent\"", "name = \"Housing\"");
    let applied = server.apply(&declared(&renamed, None)).await;
    assert_eq!(steps(&applied), ["rename category rent to \"Housing\""]);
    let (_, after) = server.rows().await;
    assert_eq!(category_id(&after, "Housing"), rent);
    assert!(category(&after, "Housing").hidden);
    assert_eq!(category_id(&after, "Cover"), insurance);

    // The declaration starts to say whether rent is hidden.
    let shown = renamed.replace(
        "name = \"Housing\"\n",
        "name = \"Housing\"\nhidden = false\n",
    );
    let applied = server.apply(&declared(&shown, None)).await;
    assert_eq!(steps(&applied), ["show category rent"]);

    // Insurance is declared under Food now: it moves there under the name a person gave it.
    assert!(shown.contains(INSURANCE));
    let moved = shown.replace(INSURANCE, "").replace(
        "name = \"Groceries\"\n",
        &format!("name = \"Groceries\"\n{INSURANCE}"),
    );
    let moved = declared(&moved, None);
    let applied = server.apply(&moved).await;
    assert_eq!(
        steps(&applied),
        ["move category insurance into its declared group"]
    );
    let (_, after) = server.rows().await;
    assert_eq!(
        names(&after)[..2],
        [
            group("Fixed", &["Housing", "Utilities"]),
            group("Food", &["Groceries", "Cover"]),
        ]
    );
    assert!(!category(&after, "Housing").hidden);
    assert!(server.apply(&moved).await.is_empty());
}

#[tokio::test]
async fn a_deleted_declared_category_stays_deleted_and_is_told_once() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, Some(AMOUNTS));
    server.apply(&declarations).await;
    let (_, before) = server.rows().await;
    let rent = category_id(&before, "Rent");
    let paid = spend(&server, &rent).await;
    assert_eq!(total_budgeted(&server).await, -170_000);

    let now = march();
    server
        .edit(async |budget| delete_category(budget.db(), now, &rent, None).await)
        .await;
    assert_eq!(total_budgeted(&server).await, -50_000);

    let gone = ["category rent (deleted in the budget)"];
    for _ in 0..2 {
        let applied = server.apply(&declarations).await;
        assert!(
            applied.is_empty(),
            "a deleted row was made again:\n{applied}"
        );
        assert_eq!(held(&applied), gone);
    }
    let (_, after) = server.rows().await;
    assert_eq!(
        names(&after)[0],
        group("Fixed", &["Utilities", "Insurance"])
    );
    assert_eq!(shown_category(&server, &paid).await, None);
    assert_eq!(total_budgeted(&server).await, -50_000);
    let record = recorded(&server, Kind::Category, "rent").await.unwrap();
    assert!(record.removed && record.row_id == rent);

    // One notice for the budget's people, with the key and the way back, and no name.
    let (filed, open) = held_notices(&server).await;
    assert_eq!((filed.len(), open), (1, 1));
    assert_eq!(filed[0].severity, "info");
    assert_eq!(filed[0].count, 1);
    assert_eq!(filed[0].file_id, Some(server.file().await.id));
    assert!(
        filed[0]
            .message
            .starts_with("1 row of the budget setup files is not applied")
    );
    let detail = filed[0].detail.clone().unwrap();
    assert!(
        detail.contains("declared restore --budget household --row <key>"),
        "{detail}"
    );
    assert!(
        detail.contains("\"removed\":[\"category rent\"]"),
        "{detail}"
    );
    assert!(!detail.contains("Rent"), "{detail}");

    // Dismissed, it is not filed again while the same rows are held.
    let file = server.file().await.id;
    resolve(
        &server.db,
        Source::Declared,
        codes::DECLARED_ROWS_HELD,
        Some(file.as_str()),
    )
    .await;
    server.apply(&declarations).await;
    assert_eq!(held_notices(&server).await.1, 0);
    assert_eq!(held_notices(&server).await.0.len(), 1);
}

#[tokio::test]
async fn a_declared_category_merged_into_another_is_not_budgeted_twice() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, Some(AMOUNTS));
    server.apply(&declarations).await;
    let (_, before) = server.rows().await;
    let rent = category_id(&before, "Rent");
    let groceries = category_id(&before, "Groceries");
    let paid = spend(&server, &rent).await;
    let budgeted = total_budgeted(&server).await;
    assert_eq!(budgeted, -170_000);

    // Rent goes into Groceries: its payment and its budgeted amount with it.
    let now = march();
    server
        .edit(async |budget| {
            delete_category(budget.db(), now, &rent, Some(groceries.as_str())).await
        })
        .await;
    assert_eq!(server.amount(&groceries, MARCH).await, Some(170_000));
    assert_eq!(total_budgeted(&server).await, budgeted);

    for _ in 0..2 {
        let applied = server.apply(&declarations).await;
        assert!(applied.is_empty(), "a merged row came back:\n{applied}");
        assert_eq!(total_budgeted(&server).await, budgeted);
    }
    let (_, after) = server.rows().await;
    assert_eq!(
        names(&after)[0],
        group("Fixed", &["Utilities", "Insurance"])
    );
    assert_eq!(server.amount(&groceries, MARCH).await, Some(170_000));
    assert_eq!(listed_under(&server, &groceries).await, 1);
    assert_eq!(
        shown_category(&server, &paid).await.as_deref(),
        Some(groceries.as_str())
    );

    // Enforced amounts bring Groceries to its own amount; Rent's goes nowhere.
    let enforced = HOUSEHOLD.replace("owner = \"ada\"", "owner = \"ada\"\nenforce_amounts = true");
    let applied = server.apply(&declared(&enforced, Some(AMOUNTS))).await;
    assert_eq!(steps(&applied), ["set the 2026-03 amount of groceries"]);
    assert_eq!(total_budgeted(&server).await, -50_000);
}

#[tokio::test]
async fn a_hand_made_row_with_a_deleted_declared_rows_name_is_left_alone() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, None);
    server.apply(&declarations).await;
    let (_, before) = server.rows().await;
    let rent = category_id(&before, "Rent");
    let food = group_id(&before, "Food");

    let now = march();
    server
        .edit(async |budget| delete_category(budget.db(), now, &rent, None).await)
        .await;
    let made = new_id();
    server
        .edit(async |budget| create_category(budget.db(), &made, "rent", &food, false).await)
        .await;

    // The key has a record: it does not take a row of its name from another group.
    let applied = server.apply(&declarations).await;
    assert!(applied.is_empty(), "a hand-made row was taken:\n{applied}");
    let (_, after) = server.rows().await;
    assert_eq!(names(&after)[1], group("Food", &["rent", "Groceries"]));
    assert_eq!(category_id(&after, "rent"), made);
    let record = recorded(&server, Kind::Category, "rent").await.unwrap();
    assert!(record.removed && record.row_id == rent);
}

#[tokio::test]
async fn a_deleted_declared_group_stays_deleted_until_it_is_restored_with_its_categories() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, Some(AMOUNTS));
    server.apply(&declarations).await;
    let (_, before) = server.rows().await;
    let fixed = group_id(&before, "Fixed");

    let now = march();
    server
        .edit(async |budget| delete_category_group(budget.db(), now, &fixed, None).await)
        .await;
    assert_eq!(total_budgeted(&server).await, -50_000);

    // The group and each category that went with it are remembered one by one.
    let gone = [
        "group fixed (deleted in the budget)",
        "category rent (deleted in the budget)",
        "category utilities (deleted in the budget)",
        "category insurance (deleted in the budget)",
    ];
    let applied = server.apply(&declarations).await;
    assert!(applied.is_empty(), "a deleted group came back:\n{applied}");
    assert_eq!(held(&applied), gone);
    let (_, after) = server.rows().await;
    assert_eq!(names(&after)[0], group("Food", &["Groceries"]));
    assert_eq!(total_budgeted(&server).await, -50_000);

    // A category declared under it later waits for the group, and the notice says so once.
    let water = "[[category_groups.categories]]\nkey = \"water\"\nname = \"Water\"\n\n";
    let grown = HOUSEHOLD.replace(RENT, &format!("{RENT}{water}"));
    let grown = declared(&grown, Some(AMOUNTS));
    let waiting = "category water (its declared group is not in the budget)";
    for _ in 0..2 {
        let applied = server.apply(&grown).await;
        assert!(
            applied.is_empty(),
            "a row was made without its group:\n{applied}"
        );
        assert_eq!(held(&applied).len(), 5);
        assert!(held(&applied).contains(&waiting.to_owned()));
    }
    assert!(recorded(&server, Kind::Category, "water").await.is_none());
    let (filed, open) = held_notices(&server).await;
    assert_eq!((filed.len(), open), (1, 1));
    assert_eq!((filed[0].count, filed[0].severity.as_str()), (2, "warning"));
    let detail = filed[0].detail.clone().unwrap();
    assert!(
        detail.contains("\"group_missing\":[\"category water\"]"),
        "{detail}"
    );

    // Restoring the group restores the categories that went with it.
    let rows = ["fixed".to_owned()];
    let restored = restore(&server.db, &grown, "household", &rows)
        .await
        .unwrap();
    assert_eq!(restored.len(), 4);
    assert_eq!(restored[0], (Kind::Group, "fixed".to_owned()));
    let applied = server.apply(&grown).await;
    let count = |wanted: fn(&Action) -> bool| applied.steps().filter(|(_, a)| wanted(a)).count();
    assert_eq!(count(|a| matches!(a, Action::CreateGroup { .. })), 1);
    assert_eq!(count(|a| matches!(a, Action::CreateCategory { .. })), 4);
    assert_eq!(count(|a| matches!(a, Action::SetAmount { .. })), 1);
    assert!(held(&applied).is_empty());
    let (_, after) = server.rows().await;
    assert_eq!(
        names(&after)[..2],
        [
            group("Fixed", &["Rent", "Water", "Utilities", "Insurance"]),
            group("Food", &["Groceries"]),
        ]
    );
    assert_ne!(group_id(&after, "Fixed"), fixed);
    assert_eq!(total_budgeted(&server).await, -170_000);
    assert_eq!(held_notices(&server).await.1, 0);
    assert!(server.apply(&grown).await.is_empty());
}

#[tokio::test]
async fn a_deleted_row_whose_key_leaves_the_declaration_and_returns_is_made_again() {
    let server = Server::new().await;
    server.apply(&declared(HOUSEHOLD, Some(AMOUNTS))).await;
    let (_, before) = server.rows().await;
    let rent = category_id(&before, "Rent");
    let now = march();
    server
        .edit(async |budget| delete_category(budget.db(), now, &rent, None).await)
        .await;
    server.apply(&declared(HOUSEHOLD, Some(AMOUNTS))).await;

    // Without the key the record goes, and nothing is held any more.
    assert!(HOUSEHOLD.contains(RENT));
    let without = HOUSEHOLD.replace(RENT, "");
    let without = declared(&without, Some("[household]\ngroceries = 50000\n"));
    let applied = server.apply(&without).await;
    assert!(applied.is_empty() && held(&applied).is_empty(), "{applied}");
    assert!(recorded(&server, Kind::Category, "rent").await.is_none());
    assert_eq!(held_notices(&server).await.1, 0);

    let applied = server.apply(&declared(HOUSEHOLD, Some(AMOUNTS))).await;
    assert_eq!(
        steps(&applied),
        [
            "create category rent \"Rent\"",
            "set the 2026-03 amount of rent"
        ]
    );
    let (_, after) = server.rows().await;
    assert_eq!(names(&after), household_names());
    assert_ne!(category_id(&after, "Rent"), rent);
    assert_eq!(total_budgeted(&server).await, -170_000);
}

#[tokio::test]
async fn the_restore_command_brings_back_only_a_row_a_person_deleted() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, Some(AMOUNTS));
    server.apply(&declarations).await;
    let (_, before) = server.rows().await;
    let rent = category_id(&before, "Rent");
    let now = march();
    server
        .edit(async |budget| delete_category(budget.db(), now, &rent, None).await)
        .await;
    server.apply(&declarations).await;

    // A live row, an unknown key and an unknown budget are refused, and nothing is written.
    let keys = |keys: &[&str]| -> Vec<String> { keys.iter().map(|k| (*k).to_owned()).collect() };
    for (budget, rows) in [
        ("household", keys(&["rent", "utilities"])),
        ("household", keys(&["nothing"])),
        ("elsewhere", keys(&["rent"])),
    ] {
        let refused = restore(&server.db, &declarations, budget, &rows).await;
        assert!(
            matches!(refused, Err(DeclaredError::Refused(_))),
            "{rows:?}"
        );
    }
    assert!(
        recorded(&server, Kind::Category, "rent")
            .await
            .unwrap()
            .removed
    );

    let restored = restore(&server.db, &declarations, "household", &keys(&["rent"])).await;
    assert_eq!(restored.unwrap(), [(Kind::Category, "rent".to_owned())]);
    let applied = server.apply(&declarations).await;
    assert_eq!(
        steps(&applied),
        [
            "create category rent \"Rent\"",
            "set the 2026-03 amount of rent"
        ]
    );
    let (_, after) = server.rows().await;
    assert_eq!(names(&after), household_names());
    let again = recorded(&server, Kind::Category, "rent").await.unwrap();
    assert!(!again.removed && again.row_id == category_id(&after, "Rent"));
    assert!(server.apply(&declarations).await.is_empty());
}

#[tokio::test]
async fn a_name_a_person_took_holds_back_one_row_and_never_the_whole_apply() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, None);
    server.apply(&declarations).await;
    let (_, before) = server.rows().await;
    let rent = category_id(&before, "Rent");
    let utilities = category_id(&before, "Utilities");
    let fixed = group_id(&before, "Fixed");

    // Declared Rent is renamed, and a hand-made category takes its name.
    let made = new_id();
    server
        .edit(async |budget| rename_category(budget.db(), &rent, "Lodging").await)
        .await;
    server
        .edit(async |budget| create_category(budget.db(), &made, "Rent", &fixed, false).await)
        .await;
    let applied = server.apply(&declarations).await;
    assert!(applied.is_empty() && held(&applied).is_empty(), "{applied}");

    // The declaration wants that name for Utilities, and renames Groceries as well.
    let clashing = HOUSEHOLD
        .replace("name = \"Utilities\"", "name = \"Rent\"")
        .replace(
            "name = \"Rent\"\n\n[[category_groups.categories]]\nkey = \"utilities\"",
            "name = \"Home\"\n\n[[category_groups.categories]]\nkey = \"utilities\"",
        )
        .replace("name = \"Groceries\"", "name = \"Shopping\"");
    let clashing = declared(&clashing, None);
    let waiting = ["category utilities (another row holds its declared name)"];
    let applied = server.apply(&clashing).await;
    assert_eq!(
        steps(&applied),
        [
            "rename category rent to \"Home\"",
            "rename category groceries to \"Shopping\""
        ]
    );
    assert_eq!(held(&applied), waiting);
    let again = server.apply(&clashing).await;
    assert!(again.is_empty(), "{again}");
    assert_eq!(held(&again), waiting);
    let (filed, open) = held_notices(&server).await;
    assert_eq!((filed.len(), open), (1, 1));
    assert_eq!((filed[0].count, filed[0].severity.as_str()), (1, "warning"));

    // The name is given up: the row that waited takes it, and the notice goes.
    server
        .edit(async |budget| rename_category(budget.db(), &made, "Old rent").await)
        .await;
    let applied = server.apply(&clashing).await;
    assert_eq!(steps(&applied), ["rename category utilities to \"Rent\""]);
    assert!(held(&applied).is_empty());
    let (_, after) = server.rows().await;
    assert_eq!(
        names(&after)[0],
        group("Fixed", &["Old rent", "Home", "Rent", "Insurance"])
    );
    assert_eq!(category_id(&after, "Rent"), utilities);
    assert_eq!(held_notices(&server).await.1, 0);
    assert!(server.apply(&clashing).await.is_empty());
}

#[tokio::test]
async fn a_new_declared_key_adopts_the_one_hand_made_row_of_its_name() {
    let server = Server::new().await;
    server.apply(&declared(HOUSEHOLD, None)).await;
    let (_, before) = server.rows().await;
    let fixed = group_id(&before, "Fixed");
    let made = new_id();
    server
        .edit(async |budget| create_category(budget.db(), &made, "coffee", &fixed, false).await)
        .await;

    let coffee = "\n[[category_groups.categories]]\nkey = \"coffee\"\nname = \"Coffee\"\n";
    let grown = HOUSEHOLD.replace(INSURANCE, &format!("{INSURANCE}{coffee}"));
    let grown = declared(&grown, None);
    let applied = server.apply(&grown).await;
    assert_eq!(
        steps(&applied),
        [
            "adopt category \"coffee\" as coffee",
            "rename category coffee to \"Coffee\"",
            "reorder category coffee"
        ]
    );
    let (_, after) = server.rows().await;
    assert_eq!(
        names(&after)[0],
        group("Fixed", &["Rent", "Utilities", "Insurance", "Coffee"])
    );
    assert_eq!(category_id(&after, "Coffee"), made);
    assert!(server.apply(&grown).await.is_empty());
}

#[tokio::test]
async fn the_first_apply_after_an_upgrade_records_declared_values_and_touches_no_row() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, Some(AMOUNTS));
    server.apply(&declarations).await;
    let (_, before) = server.rows().await;
    let rent = category_id(&before, "Rent");
    let utilities = category_id(&before, "Utilities");
    let insurance = category_id(&before, "Insurance");
    let food = group_id(&before, "Food");

    // What a person did under the code before: a rename, a move and a delete.
    let now = march();
    server
        .edit(async |budget| rename_category(budget.db(), &rent, "Lodging").await)
        .await;
    server
        .edit(async |budget| move_category(budget.db(), &utilities, &food, None).await)
        .await;
    server
        .edit(async |budget| delete_category(budget.db(), now, &insurance, None).await)
        .await;
    // The records as that code left them: a key and its row, nothing applied.
    let rows = declared_row::Entity::find().all(&server.db).await.unwrap();
    assert_eq!(rows.len(), 10);
    for row in rows {
        let old = declared_row::Model::new(&row.file_id, row.kind, &row.key, &row.row_id);
        save_declared_row(&server.db, old).await.unwrap();
    }
    let edited = server.rows().await;
    let budgeted = total_budgeted(&server).await;

    let applied = server.apply(&declarations).await;
    assert!(applied.is_empty(), "the upgrade touched a row:\n{applied}");
    assert_eq!(
        held(&applied),
        ["category insurance (deleted in the budget)"]
    );
    assert_eq!(server.rows().await, edited);
    assert_eq!(total_budgeted(&server).await, budgeted);
    let record = recorded(&server, Kind::Category, "rent").await.unwrap();
    assert_eq!(record.row_id, rent);
    assert_eq!(record.applied_name.as_deref(), Some("Rent"));
    assert_eq!(record.applied_group.as_deref(), Some("fixed"));
    assert_eq!(record.applied_after.as_deref(), Some(""));
    let moved = recorded(&server, Kind::Category, "utilities")
        .await
        .unwrap();
    assert_eq!(moved.applied_group.as_deref(), Some("fixed"));
    let account = recorded(&server, Kind::Account, "savings").await.unwrap();
    assert_eq!(account.applied_kind.as_deref(), Some("savings"));
    assert_eq!(account.applied_off_budget, Some(true));
    assert!(server.apply(&declarations).await.is_empty());
    assert_eq!(server.rows().await, edited);

    // From here a changed declaration is told from the person's edits.
    let renamed = HOUSEHOLD.replace("name = \"Rent\"", "name = \"Housing\"");
    let applied = server.apply(&declared(&renamed, Some(AMOUNTS))).await;
    assert_eq!(steps(&applied), ["rename category rent to \"Housing\""]);
}

#[tokio::test]
async fn a_persons_account_rename_and_delete_stay_and_a_changed_declaration_is_applied() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, None);
    server.apply(&declarations).await;
    let (accounts, _) = server.rows().await;
    let id = |name: &str| {
        let found = accounts.iter().find(|account| account.name == name);
        found.unwrap().id.clone()
    };
    let (checking, savings) = (id("Checking"), id("Savings"));
    server
        .edit(async |budget| rename_account(budget.db(), &checking, "Daily").await)
        .await;
    server
        .edit(async |budget| delete_account(budget.db(), &savings).await)
        .await;

    let applied = server.apply(&declarations).await;
    assert!(applied.is_empty(), "an account edit was undone:\n{applied}");
    assert_eq!(held(&applied), ["account savings (deleted in the budget)"]);
    let (after, _) = server.rows().await;
    assert_eq!(after.len(), 1);
    assert_eq!(
        (after[0].name.as_str(), after[0].offbudget),
        ("Daily", false)
    );

    // Name, type and side each follow the declaration once it changes them.
    let changed = HOUSEHOLD.replace(
        "name = \"Checking\"\ntype = \"checking\"\n",
        "name = \"Wallet\"\ntype = \"cash\"\noff_budget = true\n",
    );
    let changed = declared(&changed, None);
    let applied = server.apply(&changed).await;
    assert_eq!(
        steps(&applied),
        [
            "rename account checking to \"Wallet\"",
            "make account checking a cash account",
            "put account checking off budget"
        ]
    );
    let (after, _) = server.rows().await;
    assert_eq!(
        (after[0].name.as_str(), after[0].offbudget),
        ("Wallet", true)
    );
    assert_eq!(after[0].id, checking);
    let kinds = account_kinds(&server.db, &server.file().await.id)
        .await
        .unwrap();
    assert_eq!(kinds.get(&checking).map(String::as_str), Some("cash"));
    assert!(server.apply(&changed).await.is_empty());
}
