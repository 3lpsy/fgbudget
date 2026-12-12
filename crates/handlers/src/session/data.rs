use fgbudget_auth::Actor;
use fgbudget_extractors::{ScopeSettings, default_budget};
use fgbudget_guards::is_file_administrator;
use fgbudget_orm::DbConnection;
use fgbudget_queries::{list_file_users, list_visible_files};
use fgbudget_wire::{BudgetData, UserData};
use fgbudget_wire_meta::ApiError;

/// The name to show for a user: the one they chose, else the provider's.
pub(crate) fn shown_name(display_name: Option<&str>, user_name: &str) -> String {
    let chosen = display_name.map(str::trim).filter(|name| !name.is_empty());
    chosen.unwrap_or(user_name).to_owned()
}

/// The budgets the actor may open, oldest first, with the default marked.
pub(crate) async fn budgets_of(
    db: &DbConnection,
    actor: &Actor,
    settings: &ScopeSettings,
) -> Result<Vec<BudgetData>, ApiError> {
    let files = list_visible_files(db, &actor.user_id, actor.is_admin()).await?;
    let mut users = list_file_users(db, &files).await?;
    let default = default_budget(&files, settings.default_budget.as_deref());
    let default = default.map(|file| file.id.clone());
    let mut budgets = Vec::with_capacity(files.len());
    for file in files {
        let people = users.remove(&file.id).unwrap_or_default();
        let owner = people.into_iter().find(|person| person.is_owner);
        let owner = match owner {
            Some(person) => UserData {
                display_name: shown_name(
                    person.user.display_name.as_deref(),
                    &person.user.user_name,
                ),
                id: person.user.id,
            },
            None => UserData {
                id: file.owner_id.clone(),
                display_name: String::new(),
            },
        };
        budgets.push(BudgetData {
            // The rule the bank endpoints enforce, so the UI offers only what would be allowed.
            can_manage: is_file_administrator(actor, &file),
            is_default: default.as_deref() == Some(file.id.as_str()),
            id: file.id,
            name: file.name,
            owner,
        });
    }
    Ok(budgets)
}
