// Each test file uses its own part of these helpers.
#![allow(dead_code)]

use fgbudget_actual_orm::zero_budget;
use fgbudget_actual_queries::{Account, CategoryGroup, accounts, category_groups};
use fgbudget_changes::{ChangeError, Now};
use fgbudget_declared::{Declarations, Plan, Target, apply, file_id, plan};
use fgbudget_file_store::FileId;
use fgbudget_open_budgets::Registry;
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::find_file;
use fgbudget_sync_core::{Budget, Change};
use sea_orm::EntityTrait;

pub const FILE: &str = "household.toml";

/// A budget with every kind of declared thing; the tests change it by replacing text.
pub const HOUSEHOLD: &str = r#"
key = "household"
name = "Household"
owner = "ada"
members = ["bo"]

[[users]]
user_name = "ada"
display_name = "Ada Example"
role = "ADMIN"

[[users]]
user_name = "bo"
role = "BASIC"

[[accounts]]
key = "checking"
name = "Checking"
type = "checking"

[[accounts]]
key = "savings"
name = "Savings"
type = "savings"
off_budget = true

[[category_groups]]
key = "fixed"
name = "Fixed"

[[category_groups.categories]]
key = "rent"
name = "Rent"

[[category_groups.categories]]
key = "utilities"
name = "Utilities"

[[category_groups.categories]]
key = "insurance"
name = "Insurance"
hidden = true

[[category_groups]]
key = "food"
name = "Food"

[[category_groups.categories]]
key = "groceries"
name = "Groceries"

[[category_groups]]
key = "income"
name = "Income"
income = true

[[category_groups.categories]]
key = "salary"
name = "Salary"
"#;

pub const AMOUNTS: &str = "[household]\nrent = 120000\ngroceries = 50000\n";

pub fn declared(text: &str, amounts: Option<&str>) -> Declarations {
    let files = [(FILE.to_owned(), text.to_owned())];
    Declarations::parse(&files, amounts.map(|text| ("amounts.toml", text)), None).unwrap()
}

/// 2026-03-05T14:22:07.123Z, and that day.
pub fn march() -> Now {
    Now {
        millis: 1_772_720_527_123,
        today: "2026-03-05".parse().unwrap(),
    }
}

/// A server's state on a temporary data directory: its database and its one registry.
pub struct Server {
    pub db: DbConnection,
    pub registry: Registry,
    pub data: tempfile::TempDir,
}

impl Server {
    pub async fn new() -> Self {
        let data = tempfile::tempdir().unwrap();
        let db = fgbudget_migrations::connect(&data.path().join("server.db"))
            .await
            .unwrap();
        Self {
            registry: Registry::new(data.path(), db.clone()),
            db,
            data,
        }
    }

    pub fn target(&self) -> Target<'_> {
        Target {
            db: &self.db,
            budgets: &self.registry,
            data_dir: self.data.path(),
        }
    }

    pub async fn plan(&self, declarations: &Declarations) -> Plan {
        plan(self.target(), declarations, march()).await.unwrap()
    }

    pub async fn apply(&self, declarations: &Declarations) -> Plan {
        apply(self.target(), declarations, march()).await.unwrap()
    }

    /// The row of the declared budget `household`.
    pub async fn file(&self) -> file::Model {
        let found = find_file(&self.db, &file_id("household")).await.unwrap();
        found.unwrap()
    }

    /// What the budget holds: its accounts, and its groups with their categories, in the
    /// order a client shows them.
    pub async fn rows(&self) -> (Vec<Account>, Vec<CategoryGroup>) {
        let file = self.file().await;
        let mut lease = self.registry.lock(&FileId::parse(&file.id).unwrap()).await;
        let budget = lease.budget(&file, march().millis).await.unwrap();
        let accounts = accounts(budget.db()).await.unwrap();
        (accounts, category_groups(budget.db()).await.unwrap())
    }

    /// A change as a person makes it in a client: built against the budget, then emitted.
    pub async fn edit<F>(&self, build: F)
    where
        F: AsyncFnOnce(&Budget) -> Result<Vec<Change>, ChangeError>,
    {
        let file = self.file().await;
        let mut lease = self.registry.lock(&FileId::parse(&file.id).unwrap()).await;
        let budget = lease.budget(&file, march().millis).await.unwrap();
        let changes = build(budget).await.unwrap();
        lease.emit(&file, &changes, march().millis).await.unwrap();
    }

    /// The budgeted amount of a category in a month (`YYYYMM`), if it has a row.
    pub async fn amount(&self, category: &str, month: i64) -> Option<i64> {
        let file = self.file().await;
        let mut lease = self.registry.lock(&FileId::parse(&file.id).unwrap()).await;
        let budget = lease.budget(&file, march().millis).await.unwrap();
        let id = format!("{month}-{category}");
        let row = zero_budget::Entity::find_by_id(id).one(budget.db()).await;
        row.unwrap().and_then(|row| row.amount)
    }
}

/// The names of the groups, each with its category names, as shown.
pub fn names(groups: &[CategoryGroup]) -> Vec<(String, Vec<String>)> {
    let named = |group: &CategoryGroup| {
        let categories = group.categories.iter().map(|c| c.name.clone());
        (group.name.clone(), categories.collect())
    };
    groups.iter().map(named).collect()
}

/// The id of the category with this name, wherever it is.
pub fn category_id(groups: &[CategoryGroup], name: &str) -> String {
    let mut all = groups.iter().flat_map(|group| &group.categories);
    let found = all.find(|category| category.name == name);
    found
        .unwrap_or_else(|| panic!("no category {name}"))
        .id
        .clone()
}

pub fn group_id(groups: &[CategoryGroup], name: &str) -> String {
    let found = groups.iter().find(|group| group.name == name);
    found
        .unwrap_or_else(|| panic!("no group {name}"))
        .id
        .clone()
}

/// `HOUSEHOLD` with `owner`, `members` and `[[users]]` left to the people file.
pub fn household_without_people() -> String {
    let start = HOUSEHOLD.find("owner = ").unwrap();
    let end = HOUSEHOLD.find("[[accounts]]").unwrap();
    format!("{}{}", &HOUSEHOLD[..start], &HOUSEHOLD[end..])
}

/// A budget with the people file `people.toml`.
pub fn declared_with_people(
    text: &str,
    people: &str,
) -> Result<Declarations, fgbudget_declared::DeclaredError> {
    let files = [(FILE.to_owned(), text.to_owned())];
    Declarations::parse(&files, None, Some(("people.toml", people)))
}
