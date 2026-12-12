use sea_orm::DatabaseConnection;
use serde_json::Value;

use super::{
    create_dashboard_table, messages_pending, multiple_dashboards, prefs, remove_cache,
    reports_move_selected_categories,
};
use crate::error::MigrateError;
use crate::migration::Code;

/// Runs one of the migrations upstream wrote as code.
pub(crate) async fn run(
    code: Code,
    id: i64,
    db: &DatabaseConnection,
    metadata: Option<&Value>,
) -> Result<(), MigrateError> {
    match code {
        Code::RemoveCache => remove_cache::run(id, db).await,
        Code::ReportsMoveSelectedCategories => reports_move_selected_categories::run(id, db).await,
        Code::CreateDashboardTable => Ok(create_dashboard_table::run(db).await?),
        Code::Prefs => Ok(prefs::run(db, metadata).await?),
        Code::MultipleDashboards => Ok(multiple_dashboards::run(db).await?),
        Code::AddMessagesPending => Ok(messages_pending::run(db).await?),
    }
}
