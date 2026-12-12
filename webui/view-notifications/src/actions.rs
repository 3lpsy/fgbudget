use fgbudget_webui_model::{Backend, BackendError};

/// Marks each notice read, one call after another: the API has no call for several. One that
/// is already gone is passed over; anything else stops the run. Answers how many were marked.
pub(crate) async fn mark_each(backend: &dyn Backend, ids: &[i64]) -> Result<usize, BackendError> {
    let mut marked = 0;
    for id in ids {
        match backend.mark_notice_read(*id).await {
            Ok(()) => marked += 1,
            Err(error) if error.is_not_found() => {}
            Err(error) => return Err(error),
        }
    }
    Ok(marked)
}
