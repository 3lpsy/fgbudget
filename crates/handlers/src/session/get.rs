use fgbudget_auth::Actor;
use fgbudget_extractors::ScopeSettings;
use fgbudget_orm::DbConnection;
use fgbudget_orm::user::Role;
use fgbudget_wire::{BudgetRefData, ServerRole, SessionData, UserData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{budgets_of, shown_name};

/// Who is asking, what they may open and whether they may write.
pub async fn handle(
    db: &DbConnection,
    actor: &Actor,
    settings: &ScopeSettings,
) -> Result<ResponseData<SessionData>, ApiError> {
    let budgets = budgets_of(db, actor, settings).await?;
    let default = budgets.iter().find(|budget| budget.is_default);
    let budget = default.map(|budget| BudgetRefData {
        id: budget.id.clone(),
        name: budget.name.clone(),
    });
    Ok(ResponseData::from_data(SessionData {
        user: UserData {
            id: actor.user_id.clone(),
            display_name: shown_name(actor.display_name.as_deref(), &actor.user_name),
        },
        role: match actor.role {
            Role::Admin => ServerRole::Admin,
            Role::Basic => ServerRole::Basic,
        },
        budget,
        budgets,
        can_write: !actor.is_read_only(),
        can_manage_api_keys: actor.is_session(),
    }))
}
