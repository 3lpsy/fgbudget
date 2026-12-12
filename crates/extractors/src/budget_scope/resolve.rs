use fgbudget_auth::Actor;
use fgbudget_guards::{GuardError, ensure_file_reader};
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::{find_file, is_id, list_visible_files};
use fgbudget_wire_meta::ApiError;

/// The budget a request without `budget=` addresses, out of the files its actor may open: the
/// configured default when it is among them, else the only one there is.
pub fn default_budget<'a>(
    files: &'a [file::Model],
    configured: Option<&str>,
) -> Option<&'a file::Model> {
    let configured = configured.and_then(|id| files.iter().find(|file| file.id == id));
    configured.or(match files {
        [only] => Some(only),
        _ => None,
    })
}

// A file the actor may not open answers as one that does not exist, so ids cannot be probed.
fn not_found() -> ApiError {
    ApiError::not_found("Budget not found")
}

/// The file a request addresses, authorized: the one it names, else the actor's default.
pub(super) async fn resolve(
    db: &DbConnection,
    actor: &Actor,
    named: Option<&str>,
    configured: Option<&str>,
) -> Result<file::Model, ApiError> {
    let Some(id) = named else {
        let files = list_visible_files(db, &actor.user_id, actor.is_admin()).await?;
        return match default_budget(&files, configured) {
            Some(file) => {
                fgbudget_trace_context::note_budget(&file.id);
                Ok(file.clone())
            }
            None if files.is_empty() => Err(ApiError::budget_required(
                "No budget to open: upload one from an Actual client first",
            )),
            None => Err(ApiError::budget_required(
                "Several budgets are open to you: name one with ?budget=",
            )),
        };
    };
    if !is_id(id) {
        return Err(ApiError::invalid("budget must be a budget file id"));
    }
    let file = find_file(db, id).await?.filter(|file| !file.deleted);
    let file = file.ok_or_else(not_found)?;
    match ensure_file_reader(db, actor, &file).await {
        Ok(()) => {
            // Named only once the actor may open it, so no log line holds a guessed id.
            fgbudget_trace_context::note_budget(&file.id);
            Ok(file)
        }
        Err(GuardError::Denied(_)) => Err(not_found()),
        Err(GuardError::Query(error)) => Err(error.into()),
    }
}
