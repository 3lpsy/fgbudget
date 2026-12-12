use std::sync::Arc;

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use fgbudget_actual_file::{Metadata, create, pack_dir};
use fgbudget_actual_queries::{Page, Transaction, TransactionFilter, payees, rules, transactions};
use fgbudget_changes::{
    NewAccount, NewTransaction, add_transactions, create_account, create_category,
    create_category_group, create_payee, new_id,
};
use fgbudget_file_store::FileId;
use fgbudget_open_budgets::Registry;
use fgbudget_orm::user::Role;
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::{NewFile, NewUser, insert_file, insert_user};
use fgbudget_sync_core::Change;
use fgbudget_writes::{Tz, apply_changes, now_of};
use tempfile::TempDir;

/// The budget file every fixture works on.
pub const FILE: &str = "file-1";
/// Its one account, on budget.
pub const ACCOUNT: &str = "checking";
/// Its two categories, `Groceries` and `Pets`, beside the stock ones a new budget has.
pub const FOOD: &str = "food";
pub const PETS: &str = "pets";
const GROUP: &str = "everyday";

/// Noon UTC of a day written `2026-03-10`.
pub fn at(day: &str) -> DateTime<Utc> {
    let day = NaiveDate::parse_from_str(day, "%Y-%m-%d").unwrap();
    day.and_time(NaiveTime::from_hms_opt(12, 0, 0).unwrap())
        .and_utc()
}

/// A server's data on a temporary directory: the database, the registry and one uploaded
/// budget with an account and two categories.
pub struct Home {
    _dir: TempDir,
    pub db: DbConnection,
    pub budgets: Arc<Registry>,
    pub file: file::Model,
}

impl Home {
    pub async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = fgbudget_migrations::connect(&dir.path().join("server.db"))
            .await
            .unwrap();
        let owner = NewUser {
            user_name: "ada".to_owned(),
            display_name: None,
            role: Role::Admin,
            enabled: true,
            is_owner: true,
        };
        let owner = insert_user(&db, owner).await.unwrap();
        let budgets = Arc::new(Registry::new(dir.path(), db.clone()));
        let scratch = dir.path().join("scratch");
        let budget = create(&scratch, &Metadata::new(FILE, "Invented"))
            .await
            .unwrap();
        budget.close().await.unwrap();
        let zip = pack_dir(&scratch).await.unwrap();
        let new = NewFile {
            id: FILE.to_owned(),
            group_id: format!("group-{FILE}"),
            sync_version: Some(2),
            name: "Invented".to_owned(),
            owner_id: owner.id,
        };
        let file = insert_file(&db, new).await.unwrap();
        let now = now_of(Tz::UTC, at("2026-03-01")).unwrap();
        {
            let mut lease = budgets.lock(&FileId::parse(FILE).unwrap()).await;
            let staged = lease.stage(&zip).await.unwrap();
            lease.store_blob(&zip).await.unwrap();
            lease
                .install(staged, &format!("group-{FILE}"), now.millis)
                .await
                .unwrap();
        }
        let home = Self {
            _dir: dir,
            db,
            budgets,
            file,
        };
        home.seed().await;
        home
    }

    async fn seed(&self) {
        let now = now_of(Tz::UTC, at("2026-03-01")).unwrap();
        let id = FileId::parse(FILE).unwrap();
        let mut lease = self.budgets.lock(&id).await;
        let account = NewAccount {
            id: ACCOUNT.to_owned(),
            name: "Checking".to_owned(),
            offbudget: false,
            balance: 0,
        };
        let budget = lease.budget(&self.file, now.millis).await.unwrap();
        let mut changes = create_account(budget.db(), now, &account).await.unwrap();
        changes.extend(
            create_category_group(budget.db(), GROUP, "Everyday", false, false)
                .await
                .unwrap(),
        );
        apply_changes(&mut lease, &self.file, &changes, now.millis)
            .await
            .unwrap();
        for (category, name) in [(FOOD, "Groceries"), (PETS, "Pets")] {
            let budget = lease.budget(&self.file, now.millis).await.unwrap();
            let changes = create_category(budget.db(), category, name, GROUP, false)
                .await
                .unwrap();
            apply_changes(&mut lease, &self.file, &changes, now.millis)
                .await
                .unwrap();
        }
    }

    /// The server's data directory.
    pub fn data_dir(&self) -> &std::path::Path {
        self._dir.path()
    }

    /// Applies changes as the server's own, through the one write path.
    pub async fn apply(&self, changes: &[Change], at: DateTime<Utc>) {
        let now = now_of(Tz::UTC, at).unwrap();
        let mut lease = self.budgets.lock(&FileId::parse(FILE).unwrap()).await;
        apply_changes(&mut lease, &self.file, changes, now.millis)
            .await
            .unwrap();
    }

    /// The id of the payee with this name, created when there is none.
    pub async fn payee(&self, name: &str, at: DateTime<Utc>) -> String {
        let now = now_of(Tz::UTC, at).unwrap();
        let found = {
            let mut lease = self.budgets.lock(&FileId::parse(FILE).unwrap()).await;
            let budget = lease.budget(&self.file, now.millis).await.unwrap();
            payees(budget.db())
                .await
                .unwrap()
                .into_iter()
                .find(|payee| payee.name == name)
        };
        if let Some(payee) = found {
            return payee.id;
        }
        let id = new_id();
        self.apply(&create_payee(&id, name).unwrap(), at).await;
        id
    }

    /// Enters a transaction by hand, as a phone would, and returns its id.
    pub async fn enter(
        &self,
        day: &str,
        amount: i64,
        payee: Option<&str>,
        category: Option<&str>,
    ) -> String {
        let when = at(day);
        let payee = match payee {
            Some(name) => Some(self.payee(name, when).await),
            None => None,
        };
        let now = now_of(Tz::UTC, when).unwrap();
        let new = NewTransaction {
            schedule: None,
            id: new_id(),
            account: ACCOUNT.to_owned(),
            date: day.parse().unwrap(),
            amount,
            payee,
            category: category.map(str::to_owned),
            notes: None,
            cleared: false,
            imported_id: None,
            imported_payee: None,
            parts: Vec::new(),
        };
        let mut lease = self.budgets.lock(&FileId::parse(FILE).unwrap()).await;
        let budget = lease.budget(&self.file, now.millis).await.unwrap();
        let changes = add_transactions(budget.db(), now, std::slice::from_ref(&new))
            .await
            .unwrap();
        apply_changes(&mut lease, &self.file, &changes, now.millis)
            .await
            .unwrap();
        new.id
    }

    async fn all_transactions(&self) -> Vec<Transaction> {
        let now = now_of(Tz::UTC, at("2026-03-01")).unwrap();
        let mut lease = self.budgets.lock(&FileId::parse(FILE).unwrap()).await;
        let budget = lease.budget(&self.file, now.millis).await.unwrap();
        let page = Page {
            limit: 500,
            after: None,
        };
        transactions(budget.db(), &TransactionFilter::default(), &page)
            .await
            .unwrap()
            .transactions
    }

    /// What people and the bank entered, newest first, splits with their parts. The starting
    /// balances a first sync adds are `starting_balances`.
    pub async fn transactions(&self) -> Vec<Transaction> {
        let mut rows = self.all_transactions().await;
        rows.retain(|row| !row.starting_balance_flag);
        rows
    }

    /// The budget's starting balance transactions.
    pub async fn starting_balances(&self) -> Vec<Transaction> {
        let mut rows = self.all_transactions().await;
        rows.retain(|row| row.starting_balance_flag);
        rows
    }

    /// What the cleared transactions of an account add up to, starting balance included.
    pub async fn cleared_balance(&self, account: &str) -> i64 {
        let rows = self.all_transactions().await;
        let of_account = rows
            .iter()
            .filter(|row| row.account.as_deref() == Some(account) && row.cleared);
        of_account.map(|row| row.amount).sum()
    }

    pub async fn transaction(&self, id: &str) -> Option<Transaction> {
        self.transactions()
            .await
            .into_iter()
            .find(|row| row.id == id)
    }

    /// How many live rules the budget has.
    pub async fn rule_count(&self) -> usize {
        let now = now_of(Tz::UTC, at("2026-03-01")).unwrap();
        let mut lease = self.budgets.lock(&FileId::parse(FILE).unwrap()).await;
        let budget = lease.budget(&self.file, now.millis).await.unwrap();
        rules(budget.db()).await.unwrap().len()
    }
}
