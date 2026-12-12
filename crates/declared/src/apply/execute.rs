use fgbudget_changes::{
    NewAccount, Now, create_account, create_category, create_category_group, delete_category_group,
    move_category, move_category_group, rename_account, rename_category, rename_category_group,
    set_account_on_budget, set_budget_amount, set_budget_name, set_category_hidden,
};
use fgbudget_open_budgets::Lease;
use fgbudget_orm::declared_row::{Kind, Model};
use fgbudget_orm::{DbConnection, file, user};
use fgbudget_queries::{
    NewUser, QueryError, find_user_by_name, grant_file_access, insert_user, save_declared_row,
    set_account_kind, set_file_name, set_file_owner,
};
use fgbudget_sync_core::Change;

use super::write::apply_changes;
use crate::{Action, DeclaredError, PersonName};

/// Creates a declared user: enabled, so the first sign-in under that name finds the account.
pub(super) async fn create_user(db: &DbConnection, action: &Action) -> Result<(), DeclaredError> {
    let Action::CreateUser {
        user_name,
        display_name,
        role,
        is_owner,
    } = action
    else {
        return Ok(());
    };
    let new = NewUser {
        user_name: user_name.as_str().to_owned(),
        display_name: display_name.as_ref().map(|name| name.as_str().to_owned()),
        role: *role,
        enabled: true,
        is_owner: *is_owner,
    };
    insert_user(db, new).await?;
    Ok(())
}

/// One budget being brought to its declaration, under its lease.
pub(super) struct Run<'a, 'r> {
    pub db: &'a DbConnection,
    pub lease: &'a mut Lease<'r>,
    pub file: file::Model,
    pub now: Now,
}

impl Run<'_, '_> {
    /// Carries out one step. Sharing and the recorded rows are the server database's; every
    /// change to the budget itself goes through `apply_changes`.
    pub async fn execute(&mut self, action: &Action) -> Result<(), DeclaredError> {
        match action {
            Action::SetOwner { user_name } => {
                let user = self.user(user_name).await?;
                let before = self.file.owner_id.clone();
                set_file_owner(self.db, &self.file.id, &user.id).await?;
                self.file.owner_id = user.id;
                // Nobody loses a budget to a declaration.
                self.grant(&before).await?;
            }
            Action::GrantAccess { user_name } => {
                let user = self.user(user_name).await?;
                self.grant(&user.id).await?;
            }
            Action::Adopt { kind, key, row } => {
                self.record(*kind, key, &row.id, &row.name).await?;
            }
            Action::RenameBudget { name } => {
                self.write(action).await?;
                set_file_name(self.db, &self.file.id, name).await?;
            }
            Action::CreateAccount {
                key,
                id,
                name,
                kind,
                ..
            } => {
                self.write(action).await?;
                self.record(Kind::Account, key, id, name).await?;
                // The file has no column for a kind: it is fgbudget's own note beside it.
                set_account_kind(self.db, &self.file.id, id, kind.as_str()).await?;
            }
            Action::SetAccountKind { id, kind, .. } => {
                set_account_kind(self.db, &self.file.id, id, kind.as_str()).await?;
            }
            Action::CreateGroup { key, id, name, .. } => {
                self.write(action).await?;
                self.record(Kind::Group, key, id, name).await?;
            }
            Action::CreateCategory { key, id, name, .. } => {
                self.write(action).await?;
                self.record(Kind::Category, key, id, name).await?;
            }
            _ => self.write(action).await?,
        }
        Ok(())
    }

    async fn user(&self, user_name: &PersonName) -> Result<user::Model, DeclaredError> {
        let found = find_user_by_name(self.db, user_name.as_str()).await?;
        found.ok_or_else(|| DeclaredError::Refused(format!("no user {user_name} exists")))
    }

    async fn grant(&self, user_id: &str) -> Result<(), DeclaredError> {
        match grant_file_access(self.db, &self.file.id, user_id).await {
            Ok(()) | Err(QueryError::Exists) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    /// Records a key's row at once, with the name it has: a run that stops here finds the
    /// row again, and applies whatever else is declared of it. The run's end records the rest.
    async fn record(
        &self,
        kind: Kind,
        key: &str,
        row_id: &str,
        name: &str,
    ) -> Result<(), DeclaredError> {
        let mut row = Model::new(&self.file.id, kind, key, row_id);
        row.applied_name = Some(name.to_owned());
        Ok(save_declared_row(self.db, row).await?)
    }

    async fn write(&mut self, action: &Action) -> Result<(), DeclaredError> {
        let changes = self.changes(action).await?;
        apply_changes(self.lease, &self.file, &changes, self.now.millis).await
    }

    /// The changes of a step, built by `fgbudget-changes` against the budget as it is now, as
    /// a client would make them.
    async fn changes(&mut self, action: &Action) -> Result<Vec<Change>, DeclaredError> {
        let now = self.now;
        let budget = self.lease.budget(&self.file, now.millis).await?;
        let db = budget.db();
        Ok(match action {
            Action::RenameBudget { name } => set_budget_name(name)?,
            Action::RemoveDefaultGroups { groups } => {
                let mut changes = Vec::new();
                for group in groups {
                    changes.extend(delete_category_group(db, now, &group.id, None).await?);
                }
                changes
            }
            Action::CreateAccount {
                id,
                name,
                off_budget,
                ..
            } => {
                let account = NewAccount {
                    id: id.clone(),
                    name: name.clone(),
                    offbudget: *off_budget,
                    balance: 0,
                };
                create_account(db, now, &account).await?
            }
            Action::RenameAccount { id, name, .. } => rename_account(db, id, name).await?,
            Action::SetAccountOffBudget { id, off_budget, .. } => {
                set_account_on_budget(db, id, !off_budget).await?
            }
            Action::CreateGroup {
                id,
                name,
                is_income,
                ..
            } => create_category_group(db, id, name, *is_income, false).await?,
            Action::RenameGroup { id, name, .. } => rename_category_group(db, id, name).await?,
            Action::MoveGroup { id, before, .. } => {
                move_category_group(db, id, before.as_deref()).await?
            }
            Action::CreateCategory {
                id,
                group,
                name,
                hidden,
                ..
            } => create_category(db, id, name, group, *hidden).await?,
            Action::RenameCategory { id, name, .. } => rename_category(db, id, name).await?,
            Action::SetCategoryHidden { id, hidden, .. } => {
                set_category_hidden(db, id, *hidden).await?
            }
            Action::MoveCategory { id, group, .. } => move_category(db, id, group, None).await?,
            Action::ReorderCategory {
                id, group, before, ..
            } => move_category(db, id, group, before.as_deref()).await?,
            Action::SetAmount {
                id, month, amount, ..
            } => set_budget_amount(db, *month, id, amount.0).await?,
            _ => Vec::new(),
        })
    }
}
