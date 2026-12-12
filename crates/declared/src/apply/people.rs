use std::collections::HashSet;

use fgbudget_orm::DbConnection;
use fgbudget_orm::user::Role;
use fgbudget_queries::{find_owner, find_user_by_name, list_users};

use crate::{Action, Declaration, Declarations, DeclaredError, PersonName, Problem};

/// Refuses an owner or member nobody declares and the server does not know, and a server
/// that would be left without an owner. Checked for every file before anything is written.
pub(super) async fn ensure_known(
    db: &DbConnection,
    declarations: &Declarations,
) -> Result<(), DeclaredError> {
    let existing = list_users(db).await?;
    let mut known: HashSet<&str> = existing
        .iter()
        .map(|user| user.user_name.as_str())
        .collect();
    let declared = declarations
        .budgets
        .iter()
        .flat_map(|budget| &budget.declaration.users);
    let mut has_admin = false;
    for user in declared {
        known.insert(user.user_name.as_str());
        has_admin |= user.role == Role::Admin;
    }
    let mut problems = Vec::new();
    for budget in &declarations.budgets {
        let declaration = &budget.declaration;
        let mut check = |path: &str, name: &PersonName| {
            if !known.contains(name.as_str()) {
                let rule = "no user of this name is declared or exists";
                problems.push(name.problem(&budget.file, path, rule));
            }
        };
        check("owner", &declaration.owner);
        for (index, member) in declaration.members.iter().enumerate() {
            check(&format!("members[{index}]"), member);
        }
    }
    // A first sign-in makes the owner only on a server without users, which this one will
    // not be once a declared user exists.
    let has_owner = existing.iter().any(|user| user.is_owner);
    if let (false, false, Some(first)) = (has_owner, has_admin, declarations.budgets.first()) {
        problems.push(Problem {
            file: first.file.clone(),
            path: "users".into(),
            message: "the server has no owner: declare a user with role ADMIN, who becomes it"
                .into(),
        });
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(DeclaredError::Invalid(problems))
    }
}

/// The users a run has planned so far, across budgets, and whether the server still lacks
/// its owner.
pub(super) struct People {
    lacks_owner: bool,
    planned: HashSet<String>,
}

impl People {
    pub async fn start(db: &DbConnection) -> Result<Self, DeclaredError> {
        Ok(Self {
            lacks_owner: find_owner(db).await?.is_none(),
            planned: HashSet::new(),
        })
    }

    /// The declared users that do not exist yet. An existing user is left exactly as it is:
    /// its role, its name and whether it is enabled are an admin's to change.
    pub async fn plan(
        &mut self,
        db: &DbConnection,
        declaration: &Declaration,
    ) -> Result<Vec<Action>, DeclaredError> {
        let mut actions = Vec::new();
        for user in &declaration.users {
            // By `user_name`, exactly as a sign-in is matched.
            let exists = find_user_by_name(db, user.user_name.as_str())
                .await?
                .is_some();
            if exists || !self.planned.insert(user.user_name.as_str().to_owned()) {
                continue;
            }
            let is_owner = self.lacks_owner && user.role == Role::Admin;
            self.lacks_owner &= !is_owner;
            actions.push(Action::CreateUser {
                user_name: user.user_name.clone(),
                display_name: user.display_name.clone(),
                role: user.role,
                is_owner,
            });
        }
        Ok(actions)
    }
}
