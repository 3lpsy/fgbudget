use fgbudget_auth::Actor;
use fgbudget_guards::ensure_admin;
use fgbudget_orm::{DbConnection, notice};
use fgbudget_queries::{NoticeScope, list_visible_files};
use fgbudget_wire::{NoticeData, NoticeSeverity};
use fgbudget_wire_meta::ApiError;

/// Whose notices the actor sees: an admin every one, anyone else those of the budgets they
/// may open and none of the server's own.
pub(crate) async fn scope_of(db: &DbConnection, actor: &Actor) -> Result<NoticeScope, ApiError> {
    if ensure_admin(actor).is_ok() {
        return Ok(NoticeScope::All);
    }
    let files = list_visible_files(db, &actor.user_id, false).await?;
    Ok(NoticeScope::Files(
        files.into_iter().map(|file| file.id).collect(),
    ))
}

/// A stored notice as the API shows it. A severity or a detail the server could not have
/// written is shown as a warning without detail rather than failing the whole page.
pub(crate) fn notice_data(notice: notice::Model) -> NoticeData {
    NoticeData {
        id: notice.id,
        severity: NoticeSeverity::parse(&notice.severity).unwrap_or(NoticeSeverity::Warning),
        source: notice.source,
        code: notice.code,
        message: notice.message,
        budget_id: notice.file_id,
        detail: notice
            .detail
            .and_then(|detail| serde_json::from_str(&detail).ok()),
        count: u64::try_from(notice.count).unwrap_or(1),
        first_seen_at: notice.created_at.timestamp(),
        last_seen_at: notice.last_seen_at.timestamp(),
        is_read: notice.read_at.is_some(),
    }
}
