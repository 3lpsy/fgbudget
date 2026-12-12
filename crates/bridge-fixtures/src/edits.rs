use chrono::{DateTime, Utc};
use fgbudget_actual_queries::payees;
use fgbudget_changes::{
    ChangeError, NewAccount, NewTransaction, Now, TransactionEdit, add_transactions, close_account,
    create_account, delete_category, delete_transaction, edit_transaction, new_id, reopen_account,
};
use fgbudget_file_store::FileId;
use fgbudget_sync_core::Change;
use fgbudget_writes::{Tz, apply_changes, now_of};

use crate::home::{ACCOUNT, FILE, Home, at};

/// What a client does to the budget after the fixture made it.
enum Step<'a> {
    Edit(&'a str, &'a TransactionEdit),
    Delete(&'a str),
    DeleteCategory(&'a str),
    CloseAccount(&'a str),
    ReopenAccount(&'a str),
}

impl Home {
    async fn step(&self, step: Step<'_>, when: DateTime<Utc>) {
        let now: Now = now_of(Tz::UTC, when).unwrap();
        let mut lease = self.budgets.lock(&FileId::parse(FILE).unwrap()).await;
        let budget = lease.budget(&self.file, now.millis).await.unwrap();
        let db = budget.db();
        let built: Result<Vec<Change>, ChangeError> = match step {
            Step::Edit(id, edit) => edit_transaction(db, now, id, edit).await,
            Step::Delete(id) => delete_transaction(db, id).await,
            Step::DeleteCategory(id) => delete_category(db, now, id, None).await,
            Step::CloseAccount(id) => close_account(db, now, id, None).await,
            Step::ReopenAccount(id) => reopen_account(db, id).await,
        };
        let changes = built.unwrap();
        apply_changes(&mut lease, &self.file, &changes, now.millis)
            .await
            .unwrap();
    }

    /// Edits a transaction as a client would.
    pub async fn edit(&self, id: &str, edit: &TransactionEdit, when: DateTime<Utc>) {
        self.step(Step::Edit(id, edit), when).await;
    }

    /// Files a transaction under a category, or under none.
    pub async fn categorize(&self, id: &str, category: Option<&str>, when: DateTime<Utc>) {
        let edit = TransactionEdit {
            category: Some(category.map(str::to_owned)),
            ..TransactionEdit::default()
        };
        self.edit(id, &edit, when).await;
    }

    pub async fn delete(&self, id: &str, when: DateTime<Utc>) {
        self.step(Step::Delete(id), when).await;
    }

    /// Deletes a category without a category to take its transactions.
    pub async fn delete_category(&self, id: &str, when: DateTime<Utc>) {
        self.step(Step::DeleteCategory(id), when).await;
    }

    /// Closes an account whose balance is zero; one without transactions is deleted instead.
    pub async fn close_account(&self, id: &str, when: DateTime<Utc>) {
        self.step(Step::CloseAccount(id), when).await;
    }

    pub async fn reopen_account(&self, id: &str, when: DateTime<Utc>) {
        self.step(Step::ReopenAccount(id), when).await;
    }
}

impl Home {
    /// Adds an empty on-budget account beside the fixture's own.
    pub async fn account(&self, id: &str, name: &str, when: DateTime<Utc>) {
        let now = now_of(Tz::UTC, when).unwrap();
        let new = NewAccount {
            id: id.to_owned(),
            name: name.to_owned(),
            offbudget: false,
            balance: 0,
        };
        let mut lease = self.budgets.lock(&FileId::parse(FILE).unwrap()).await;
        let budget = lease.budget(&self.file, now.millis).await.unwrap();
        let changes = create_account(budget.db(), now, &new).await.unwrap();
        apply_changes(&mut lease, &self.file, &changes, now.millis)
            .await
            .unwrap();
    }

    /// Enters a transfer from the fixture's account to `to` by hand, and returns the id of
    /// the half in the fixture's account.
    pub async fn transfer(&self, day: &str, amount: i64, to: &str) -> String {
        let now = now_of(Tz::UTC, at(day)).unwrap();
        let mut lease = self.budgets.lock(&FileId::parse(FILE).unwrap()).await;
        let budget = lease.budget(&self.file, now.millis).await.unwrap();
        let all = payees(budget.db()).await.unwrap();
        let payee = all
            .into_iter()
            .find(|payee| payee.transfer_account.as_deref() == Some(to))
            .unwrap();
        let new = NewTransaction {
            schedule: None,
            id: new_id(),
            account: ACCOUNT.to_owned(),
            date: day.parse().unwrap(),
            amount,
            payee: Some(payee.id),
            category: None,
            notes: None,
            cleared: false,
            imported_id: None,
            imported_payee: None,
            parts: Vec::new(),
        };
        let changes = add_transactions(budget.db(), now, std::slice::from_ref(&new))
            .await
            .unwrap();
        apply_changes(&mut lease, &self.file, &changes, now.millis)
            .await
            .unwrap();
        new.id
    }

    /// Enters a plain transaction without a payee by hand in any account of the budget.
    pub async fn enter_in(&self, account: &str, day: &str, amount: i64) -> String {
        let now = now_of(Tz::UTC, at(day)).unwrap();
        let new = NewTransaction {
            schedule: None,
            id: new_id(),
            account: account.to_owned(),
            date: day.parse().unwrap(),
            amount,
            payee: None,
            category: None,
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
}
