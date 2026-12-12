//! Declared budgets against a real server database and real budget files: a first run, a
//! second one, edits to the declaration, and what a person made in between.

use crate::support::{AMOUNTS, HOUSEHOLD, Server, category_id, declared, group_id, march, names};
use fgbudget_actual_file::{DB_FILE, Limits, OpenMode, open, unpack};
use fgbudget_changes::{
    Now, create_account, create_category, create_category_group, new_id, set_budget_amount,
};
use fgbudget_declared::{Action, DeclaredError, Target, apply, file_id, load, plan};
use fgbudget_file_store::FileId;
use fgbudget_open_budgets::Registry;
use fgbudget_orm::user::Role;
use fgbudget_orm::{declared_row, live_copy};
use fgbudget_queries::{
    count_users, find_file, find_user_by_name, has_file_access, list_users, set_file_deleted,
    set_live_copy_log_gap,
};
use sea_orm::EntityTrait;

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn group(name: &str, categories: &[&str]) -> (String, Vec<String>) {
    (name.to_owned(), strings(categories))
}

/// What the budget of `HOUSEHOLD` holds once applied. The income group keeps the two
/// categories every new budget file has, after the declared one.
fn household_names() -> Vec<(String, Vec<String>)> {
    vec![
        group("Fixed", &["Rent", "Utilities", "Insurance"]),
        group("Food", &["Groceries"]),
        group("Income", &["Salary", "Income", "Starting Balances"]),
    ]
}

#[tokio::test]
async fn a_first_apply_creates_people_sharing_and_rows_in_declared_order() {
    let server = Server::new().await;
    let applied = server.apply(&declared(HOUSEHOLD, Some(AMOUNTS))).await;
    assert_eq!(applied.budgets[0].file_id, file_id("household"));

    let ada = find_user_by_name(&server.db, "ada").await.unwrap().unwrap();
    let bo = find_user_by_name(&server.db, "bo").await.unwrap().unwrap();
    assert!(ada.is_owner && ada.enabled && ada.role == Role::Admin);
    assert_eq!(ada.display_name.as_deref(), Some("Ada Example"));
    assert!(!bo.is_owner && bo.enabled && bo.role == Role::Basic);

    // The row an upload leaves: a sync group, the format clients send, the owner.
    let file = server.file().await;
    assert_eq!(file.name, "Household");
    assert_eq!(file.owner_id, ada.id);
    assert_eq!(file.sync_version, Some(2));
    assert!(file.group_id.is_some() && !file.deleted);
    assert!(has_file_access(&server.db, &file.id, &bo.id).await.unwrap());
    assert!(
        !has_file_access(&server.db, &file.id, &ada.id)
            .await
            .unwrap()
    );

    let (accounts, groups) = server.rows().await;
    let listed: Vec<(&str, bool)> = accounts
        .iter()
        .map(|account| (account.name.as_str(), account.offbudget))
        .collect();
    assert_eq!(listed, [("Checking", false), ("Savings", true)]);
    // The default expense groups of a new file are gone; the income group was adopted.
    assert_eq!(names(&groups), household_names());
    let hidden: Vec<&str> = groups
        .iter()
        .flat_map(|group| &group.categories)
        .filter(|category| category.hidden)
        .map(|category| category.name.as_str())
        .collect();
    assert_eq!(hidden, ["Insurance"]);
    let rent = category_id(&groups, "Rent");
    assert_eq!(server.amount(&rent, 202_603).await, Some(120_000));
    let groceries = category_id(&groups, "Groceries");
    assert_eq!(server.amount(&groceries, 202_603).await, Some(50_000));
}

#[tokio::test]
async fn a_declared_budget_downloads_as_a_valid_file_holding_its_rows() {
    let server = Server::new().await;
    server.apply(&declared(HOUSEHOLD, None)).await;
    let file = server.file().await;
    let zip = {
        let mut lease = server
            .registry
            .lock(&FileId::parse(&file.id).unwrap())
            .await;
        let packed = lease.download(&file, march().millis).await.unwrap();
        packed.unwrap()
    };
    // The checks an upload passes, and what a client then opens.
    let dir = tempfile::tempdir().unwrap();
    let unpacked = unpack(&zip, &Limits::default(), dir.path()).await.unwrap();
    assert_eq!(unpacked.metadata.budget_name.as_deref(), Some("Household"));
    assert!(unpacked.metadata.id.starts_with("Household-"));
    assert_eq!(unpacked.metadata.reset_clock, Some(true));
    let db = open(&dir.path().join(DB_FILE), OpenMode::ReadOnly)
        .await
        .unwrap();
    let groups = fgbudget_actual_queries::category_groups(&db).await.unwrap();
    assert_eq!(names(&groups), household_names());
    let accounts = fgbudget_actual_queries::accounts(&db).await.unwrap();
    assert_eq!(accounts.len(), 2);
}

#[tokio::test]
async fn a_second_apply_plans_nothing_for_any_kind() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, Some(AMOUNTS));
    let first = server.apply(&declarations).await;
    // Every kind of step ran once.
    let ran = |wanted: fn(&Action) -> bool| first.steps().any(|(_, action)| wanted(action));
    assert!(ran(|a| matches!(a, Action::CreateUser { .. })));
    assert!(ran(|a| matches!(a, Action::CreateBudget { .. })));
    assert!(ran(|a| matches!(a, Action::GrantAccess { .. })));
    assert!(ran(|a| matches!(a, Action::RemoveDefaultGroups { .. })));
    assert!(ran(|a| matches!(a, Action::Adopt { .. })));
    assert!(ran(|a| matches!(a, Action::CreateAccount { .. })));
    assert!(ran(|a| matches!(a, Action::CreateGroup { .. })));
    assert!(ran(|a| matches!(
        a,
        Action::CreateCategory { hidden: true, .. }
    )));
    assert!(ran(|a| matches!(a, Action::SetAmount { .. })));

    let planned = server.plan(&declarations).await;
    assert!(planned.is_empty(), "planned again:\n{planned}");
    let again = server.apply(&declarations).await;
    assert!(again.is_empty(), "applied again:\n{again}");
    assert_eq!(count_users(&server.db).await.unwrap(), 2);
}

#[tokio::test]
async fn a_dry_run_plans_what_apply_does_and_writes_nothing() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, Some(AMOUNTS));
    let planned = server.plan(&declarations).await;
    assert!(!planned.is_empty());

    assert_eq!(count_users(&server.db).await.unwrap(), 0);
    let file = find_file(&server.db, &file_id("household")).await.unwrap();
    assert!(file.is_none());
    let rows = declared_row::Entity::find().all(&server.db).await.unwrap();
    assert!(rows.is_empty());
    // Only the server database is in the data directory: no budget, no leftover scratch.
    let mut left = Vec::new();
    for entry in std::fs::read_dir(server.data.path()).unwrap() {
        left.push(entry.unwrap().file_name().to_string_lossy().into_owned());
    }
    assert!(
        left.iter().all(|name| name.starts_with("server.db")),
        "{left:?}"
    );

    // The plan reads as the run does, step for step, and never shows an amount.
    let applied = server.apply(&declarations).await;
    assert_eq!(planned.to_string(), applied.to_string());
    assert!(
        planned
            .to_string()
            .contains("household: set the 2026-03 amount of rent")
    );
    assert!(!planned.to_string().contains("120000"));
}

#[tokio::test]
async fn renames_and_a_new_order_follow_the_keys() {
    let server = Server::new().await;
    server.apply(&declared(HOUSEHOLD, None)).await;
    let (accounts, groups) = server.rows().await;

    // Every name changes, Food comes before Fixed, Utilities leads its group and Insurance
    // moves to Food. The keys stay.
    let moved = "\n[[category_groups.categories]]\nkey = \"insurance\"\nname = \"Cover\"\n";
    let changed = HOUSEHOLD
        .replace("name = \"Household\"", "name = \"Our home\"")
        .replace("name = \"Checking\"", "name = \"Current\"")
        .replace(
            "\n[[category_groups.categories]]\nkey = \"insurance\"\nname = \"Insurance\"\nhidden = true\n",
            "",
        )
        .replace("name = \"Groceries\"\n", &format!("name = \"Shopping\"\n{moved}"))
        .replace("name = \"Food\"", "name = \"Eating\"");
    let fixed = "[[category_groups]]\nkey = \"fixed\"\nname = \"Fixed\"\n\n\
                 [[category_groups.categories]]\nkey = \"rent\"\nname = \"Rent\"\n\n\
                 [[category_groups.categories]]\nkey = \"utilities\"\nname = \"Utilities\"\n\n";
    let reordered = "[[category_groups.categories]]\nkey = \"utilities\"\nname = \"Power\"\n\n\
                     [[category_groups.categories]]\nkey = \"rent\"\nname = \"Rent\"\n\n";
    assert!(changed.contains(fixed));
    let without = changed.replace(fixed, "");
    let income = "[[category_groups]]\nkey = \"income\"";
    let fixed_last =
        format!("[[category_groups]]\nkey = \"fixed\"\nname = \"Housing\"\n\n{reordered}{income}");
    let changed = without.replace(income, &fixed_last);
    let declarations = declared(&changed, None);

    let applied = server.apply(&declarations).await;
    assert!(
        applied.steps().all(|(_, action)| !matches!(
            action,
            Action::CreateAccount { .. }
                | Action::CreateGroup { .. }
                | Action::CreateCategory { .. }
                | Action::Adopt { .. }
        )),
        "a rename made a row:\n{applied}"
    );
    assert_eq!(server.file().await.name, "Our home");
    let (renamed, regrouped) = server.rows().await;
    assert_eq!(renamed[0].name, "Current");
    assert_eq!(renamed[0].id, accounts[0].id);
    assert_eq!(
        names(&regrouped),
        vec![
            group("Eating", &["Shopping", "Cover"]),
            group("Housing", &["Power", "Rent"]),
            group("Income", &["Salary", "Income", "Starting Balances"]),
        ]
    );
    // The same rows under new names: a key keeps its row.
    assert_eq!(group_id(&regrouped, "Housing"), group_id(&groups, "Fixed"));
    assert_eq!(
        category_id(&regrouped, "Power"),
        category_id(&groups, "Utilities")
    );
    assert_eq!(
        category_id(&regrouped, "Cover"),
        category_id(&groups, "Insurance")
    );
    // `hidden` left out: Insurance stays as hidden as it was.
    let cover = regrouped[0].categories.iter().find(|c| c.name == "Cover");
    assert!(cover.unwrap().hidden);

    let planned = server.plan(&declarations).await;
    assert!(planned.is_empty(), "planned again:\n{planned}");
    // The budget's own name reached its metadata, where clients read it.
    let file = server.file().await;
    let mut lease = server
        .registry
        .lock(&FileId::parse(&file.id).unwrap())
        .await;
    let zip = lease
        .download(&file, march().millis)
        .await
        .unwrap()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let unpacked = unpack(&zip, &Limits::default(), dir.path()).await.unwrap();
    assert_eq!(unpacked.metadata.budget_name.as_deref(), Some("Our home"));
}

/// `text` with the two `name = "..."` values exchanged.
fn swapped(text: &str, one: &str, other: &str) -> String {
    let name = |name: &str| format!("name = \"{name}\"\n");
    assert!(text.contains(&name(one)) && text.contains(&name(other)));
    text.replace(&name(one), &name("@"))
        .replace(&name(other), &name(one))
        .replace(&name("@"), &name(other))
}

#[tokio::test]
async fn declared_rows_that_swap_names_keep_their_rows() {
    let server = Server::new().await;
    server.apply(&declared(HOUSEHOLD, None)).await;
    let (accounts, groups) = server.rows().await;

    // Two categories of one group, two groups and two accounts exchange names.
    let changed = swapped(HOUSEHOLD, "Rent", "Utilities");
    let changed = swapped(&changed, "Fixed", "Food");
    let changed = swapped(&changed, "Checking", "Savings");
    let declarations = declared(&changed, None);
    let applied = server.apply(&declarations).await;
    assert!(
        applied.steps().all(|(_, action)| matches!(
            action,
            Action::RenameAccount { .. }
                | Action::RenameGroup { .. }
                | Action::RenameCategory { .. }
        )),
        "a swap did more than rename:\n{applied}"
    );

    let (renamed, regrouped) = server.rows().await;
    assert_eq!(
        names(&regrouped),
        vec![
            group("Food", &["Utilities", "Rent", "Insurance"]),
            group("Fixed", &["Groceries"]),
            group("Income", &["Salary", "Income", "Starting Balances"]),
        ]
    );
    assert_eq!(group_id(&regrouped, "Food"), group_id(&groups, "Fixed"));
    assert_eq!(group_id(&regrouped, "Fixed"), group_id(&groups, "Food"));
    assert_eq!(
        category_id(&regrouped, "Rent"),
        category_id(&groups, "Utilities")
    );
    assert_eq!(
        category_id(&regrouped, "Utilities"),
        category_id(&groups, "Rent")
    );
    let account = |rows: &[fgbudget_actual_queries::Account], name: &str| {
        let found = rows.iter().find(|row| row.name == name);
        found.unwrap().id.clone()
    };
    assert_eq!(account(&renamed, "Savings"), account(&accounts, "Checking"));
    assert_eq!(account(&renamed, "Checking"), account(&accounts, "Savings"));
    let planned = server.plan(&declarations).await;
    assert!(planned.is_empty(), "planned again:\n{planned}");
}

#[tokio::test]
async fn what_a_person_made_survives_and_keeps_its_place() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, None);
    server.apply(&declarations).await;
    let (_, groups) = server.rows().await;
    let fixed = group_id(&groups, "Fixed");

    // A person adds a category (it goes first in its group), a group and an account.
    let now = march();
    let coffee = new_id();
    server
        .edit(async |budget| create_category(budget.db(), &coffee, "Coffee", &fixed, false).await)
        .await;
    server
        .edit(async |budget| {
            create_category_group(budget.db(), &new_id(), "Pets", false, false).await
        })
        .await;
    let tin = fgbudget_changes::NewAccount {
        id: new_id(),
        name: "Cash tin".to_owned(),
        offbudget: false,
        balance: 0,
    };
    server
        .edit(async |budget| create_account(budget.db(), now, &tin).await)
        .await;

    let planned = server.plan(&declarations).await;
    assert!(
        planned.is_empty(),
        "a hand-made row was planned for:\n{planned}"
    );
    server.apply(&declarations).await;
    let (accounts, groups) = server.rows().await;
    assert_eq!(accounts.len(), 3);
    assert_eq!(
        names(&groups),
        vec![
            group("Fixed", &["Coffee", "Rent", "Utilities", "Insurance"]),
            group("Food", &["Groceries"]),
            group("Pets", &[]),
            group("Income", &["Salary", "Income", "Starting Balances"]),
        ]
    );

    // A new declared order moves only what is declared; Coffee and Pets stay.
    let swapped = HOUSEHOLD
        .replace("key = \"rent\"\nname = \"Rent\"", "key = \"TEMP\"")
        .replace(
            "key = \"utilities\"\nname = \"Utilities\"",
            "key = \"rent\"\nname = \"Rent\"",
        )
        .replace(
            "key = \"TEMP\"",
            "key = \"utilities\"\nname = \"Utilities\"",
        );
    let declarations = declared(&swapped, None);
    server.apply(&declarations).await;
    let (_, groups) = server.rows().await;
    assert_eq!(
        names(&groups)[0],
        group("Fixed", &["Coffee", "Utilities", "Rent", "Insurance"])
    );
    assert_eq!(names(&groups)[2], group("Pets", &[]));
    assert!(server.plan(&declarations).await.is_empty());
}

#[tokio::test]
async fn an_amount_is_set_once_and_a_manual_edit_is_kept_unless_enforced() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, Some(AMOUNTS));
    server.apply(&declarations).await;
    let (_, groups) = server.rows().await;
    let rent = category_id(&groups, "Rent");
    let month = march().today.budget_month().unwrap();

    // A person budgets more for rent this month.
    server
        .edit(async |budget| set_budget_amount(budget.db(), month, &rent, 135_000).await)
        .await;
    let planned = server.plan(&declarations).await;
    assert!(
        planned.is_empty(),
        "a manual amount was planned over:\n{planned}"
    );
    server.apply(&declarations).await;
    assert_eq!(server.amount(&rent, 202_603).await, Some(135_000));

    // Enforced, the declared amount wins; and then there is nothing left to do.
    let enforced = HOUSEHOLD.replace("owner = \"ada\"", "owner = \"ada\"\nenforce_amounts = true");
    let enforced = declared(&enforced, Some(AMOUNTS));
    let applied = server.apply(&enforced).await;
    let steps: Vec<String> = applied.steps().map(|(_, a)| a.to_string()).collect();
    assert_eq!(steps, ["set the 2026-03 amount of rent"]);
    assert_eq!(server.amount(&rent, 202_603).await, Some(120_000));
    assert!(server.plan(&enforced).await.is_empty());

    // Amounts are for the current month only: April gets its own when a run happens in April.
    assert_eq!(server.amount(&rent, 202_604).await, None);
    let april = Now {
        millis: march().millis + 31 * 24 * 60 * 60 * 1000,
        today: "2026-04-05".parse().unwrap(),
    };
    let applied = apply(server.target(), &declarations, april).await.unwrap();
    assert_eq!(applied.steps().count(), 2, "{applied}");
    assert_eq!(server.amount(&rent, 202_604).await, Some(120_000));
    assert_eq!(server.amount(&rent, 202_603).await, Some(120_000));
}

#[tokio::test]
async fn a_lost_record_is_found_again_by_name_whatever_the_case() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, None);
    server.apply(&declarations).await;
    let (accounts, groups) = server.rows().await;
    declared_row::Entity::delete_many()
        .exec(&server.db)
        .await
        .unwrap();

    // Declared in another case: the rows are adopted and renamed, none is made.
    let shouted = HOUSEHOLD.replace("name = \"Rent\"", "name = \"RENT\"");
    let declarations = declared(&shouted, None);
    let applied = server.apply(&declarations).await;
    let adopted = |action: &Action| matches!(action, Action::Adopt { .. });
    assert_eq!(
        applied.steps().filter(|(_, a)| adopted(a)).count(),
        10,
        "{applied}"
    );
    let other: Vec<String> = applied
        .steps()
        .filter(|(_, action)| !adopted(action))
        .map(|(_, action)| action.to_string())
        .collect();
    assert_eq!(other, ["rename category rent to \"RENT\""]);
    let (same_accounts, same_groups) = server.rows().await;
    assert_eq!(same_accounts, accounts);
    assert_eq!(
        category_id(&same_groups, "RENT"),
        category_id(&groups, "Rent")
    );
    assert_eq!(same_groups.len(), groups.len());
    assert!(server.plan(&declarations).await.is_empty());
}

#[tokio::test]
async fn existing_people_are_never_changed_and_an_owner_change_keeps_access() {
    let server = Server::new().await;
    server.apply(&declared(HOUSEHOLD, None)).await;

    // The declaration now calls ada BASIC and makes bo the owner, with cy a new member.
    let changed = HOUSEHOLD
        .replace("role = \"ADMIN\"", "role = \"BASIC\"")
        .replace("owner = \"ada\"", "owner = \"bo\"")
        .replace("members = [\"bo\"]", "members = [\"cy\"]")
        .replace(
            "[[accounts]]\nkey = \"checking\"",
            "[[users]]\nuser_name = \"cy\"\nrole = \"BASIC\"\n\n[[accounts]]\nkey = \"checking\"",
        );
    let declarations = declared(&changed, None);
    let applied = server.apply(&declarations).await;
    let steps: Vec<String> = applied.steps().map(|(_, a)| a.to_string()).collect();
    assert_eq!(
        steps,
        [
            "create user \"cy\" (BASIC)",
            "make \"bo\" the owner",
            "give \"cy\" access"
        ]
    );
    let users = list_users(&server.db).await.unwrap();
    let ada = users.iter().find(|user| user.user_name == "ada").unwrap();
    let bo = users.iter().find(|user| user.user_name == "bo").unwrap();
    let cy = users.iter().find(|user| user.user_name == "cy").unwrap();
    // Still the server's owner and an admin, and still able to open the budget.
    assert!(ada.is_owner && ada.enabled && ada.role == Role::Admin);
    assert!(!cy.is_owner);
    let file = server.file().await;
    assert_eq!(file.owner_id, bo.id);
    assert!(
        has_file_access(&server.db, &file.id, &ada.id)
            .await
            .unwrap()
    );
    assert!(has_file_access(&server.db, &file.id, &cy.id).await.unwrap());
    assert!(server.plan(&declarations).await.is_empty());
}

#[tokio::test]
async fn people_nobody_knows_and_a_server_without_an_owner_are_refused() {
    let server = Server::new().await;
    let invalid = |error: DeclaredError| match error {
        DeclaredError::Invalid(problems) => problems
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<String>>(),
        other => panic!("expected broken rules, got {other:?}"),
    };

    let stranger = HOUSEHOLD.replace("members = [\"bo\"]", "members = [\"bo\", \"dee\"]");
    let refused = plan(server.target(), &declared(&stranger, None), march()).await;
    assert_eq!(
        invalid(refused.unwrap_err()),
        ["household.toml: members[1]: no user of this name is declared or exists"]
    );

    let no_admin = HOUSEHOLD.replace("role = \"ADMIN\"", "role = \"BASIC\"");
    let refused = apply(server.target(), &declared(&no_admin, None), march()).await;
    assert_eq!(
        invalid(refused.unwrap_err()),
        [
            "household.toml: users: the server has no owner: declare a user with role ADMIN, who becomes it"
        ]
    );
    assert_eq!(count_users(&server.db).await.unwrap(), 0);
}

#[tokio::test]
async fn a_budget_deleted_on_the_server_is_not_made_again() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, None);
    server.apply(&declarations).await;
    set_file_deleted(&server.db, &file_id("household"))
        .await
        .unwrap();
    let refused = apply(server.target(), &declarations, march()).await;
    let error = refused.unwrap_err();
    assert!(matches!(&error, DeclaredError::Budget { key, .. } if key == "household"));
    let reason = std::error::Error::source(&error).unwrap().to_string();
    assert!(reason.contains("declare it under a new key"), "{reason}");
}

#[tokio::test]
async fn a_plan_beside_the_server_reads_its_live_copy_and_writes_nothing() {
    let server = Server::new().await;
    let declarations = declared(HOUSEHOLD, Some(AMOUNTS));
    server.apply(&declarations).await;
    let id = file_id("household");
    let gap = async || {
        let row = live_copy::Entity::find_by_id(id.as_str())
            .one(&server.db)
            .await;
        row.unwrap().unwrap().log_gap
    };
    // As the server records it between a log commit and its copy's: reopening would replay.
    let between = gap().await.unwrap_or_default() ^ 0x5a5a_5a5a;
    set_live_copy_log_gap(&server.db, &id, between)
        .await
        .unwrap();

    // `declared plan` in a process of its own, beside the server and its open copy.
    let beside = Registry::new(server.data.path(), server.db.clone());
    let target = Target {
        db: &server.db,
        budgets: &beside,
        data_dir: server.data.path(),
    };
    let planned = plan(target, &declarations, march()).await.unwrap();
    assert!(planned.is_empty(), "planned:\n{planned}");
    assert_eq!(gap().await, Some(between), "the plan caught the copy up");
}

#[tokio::test]
async fn the_example_directory_loads_and_applies_to_a_new_server() {
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let amounts = examples.join("declared-amounts.toml");
    let declarations = load(&examples.join("declared"), Some(amounts.as_path()), None).await;
    let declarations = declarations.unwrap();
    let server = Server::new().await;
    server.apply(&declarations).await;
    let (accounts, groups) = server.rows().await;
    let listed: Vec<&str> = accounts.iter().map(|a| a.name.as_str()).collect();
    // By sort order within on and off budget, then by name, as clients list them.
    assert_eq!(listed, ["Checking", "Savings", "Credit card"]);
    let shown: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
    let expected = [
        "Fixed",
        "Food",
        "Living",
        "Lifestyle",
        "Set aside",
        "Savings",
        "Income",
    ];
    assert_eq!(shown, expected);
    assert!(server.plan(&declarations).await.is_empty());

    // A directory that is not there is an error that does not repeat the path.
    let missing = load(&examples.join("no-such-directory"), None, None).await;
    let text = missing.unwrap_err().to_string();
    assert_eq!(text, "could not read the declared directory");
}
