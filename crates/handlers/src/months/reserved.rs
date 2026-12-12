use fgbudget_actual_queries::CategoryGroup;
use fgbudget_notices::{Notice, Source, codes, is_filed, messages, report};
use fgbudget_orm::DbConnection;
use fgbudget_pseudo_category::is_reserved_name;

/// Tells the budget's people, once, that a stored category or group has the pseudo category's
/// name: an Actual client wrote it, and only a person may rename it. A budget without one
/// costs no statement.
pub(crate) async fn note_reserved_names(
    db: &DbConnection,
    file_id: &str,
    groups: &[CategoryGroup],
) {
    let is_taken = groups.iter().any(|group| {
        let mut categories = group.categories.iter();
        is_reserved_name(&group.name) || categories.any(|one| is_reserved_name(&one.name))
    });
    let (source, code) = (Source::Sync, codes::RESERVED_CATEGORY_NAME);
    if !is_taken || is_filed(db, source, code, Some(file_id)).await {
        return;
    }
    let notice = Notice::info(source, code, messages::RESERVED_CATEGORY_NAME);
    report(db, notice.for_budget(file_id)).await;
}
