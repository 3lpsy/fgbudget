use fgbudget_config::UserCreationMode;
use fgbudget_orm::user::{self, Role};
use fgbudget_orm::{DbConnection, begin_write};
use fgbudget_queries::{
    NewUser, QueryError, count_users, find_user_by_name, insert_user, set_display_name,
};

/// Who the provider says signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// The claim accounts are matched by.
    pub user_name: String,
    /// The provider's `name` claim.
    pub name: Option<String>,
    pub email: Option<String>,
}

/// The account an identity signs in as, or `None` when it may not sign in. The first identity
/// ever becomes the owner and an admin. After that `manual` admits only an enabled user an admin
/// created, and `login` also creates a `BASIC` account for a new identity. One write
/// transaction, so two first sign-ins cannot both become the owner.
pub async fn admit(
    db: &DbConnection,
    mode: UserCreationMode,
    identity: Identity,
) -> Result<Option<user::Model>, QueryError> {
    let txn = begin_write(db).await?;
    let is_first = count_users(&txn).await? == 0;
    let existing = find_user_by_name(&txn, &identity.user_name).await?;
    let user = match existing {
        Some(user) if !user.enabled => return Ok(None),
        Some(mut user) => {
            let has_name = user.display_name.as_deref().is_some_and(|n| !n.is_empty());
            if let (false, Some(name)) = (has_name, &identity.name) {
                set_display_name(&txn, &user.id, name).await?;
                user.display_name = Some(name.clone());
            }
            user
        }
        None if is_first || mode == UserCreationMode::Login => {
            let display_name = identity.name.or(identity.email);
            let new = NewUser {
                display_name: display_name.or_else(|| Some(identity.user_name.clone())),
                user_name: identity.user_name,
                role: if is_first { Role::Admin } else { Role::Basic },
                enabled: true,
                is_owner: is_first,
            };
            insert_user(&txn, new).await?
        }
        None => return Ok(None),
    };
    txn.commit().await?;
    Ok(Some(user))
}
