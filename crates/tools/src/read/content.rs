use base64::{Engine, engine::general_purpose::STANDARD};
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers_mail as mail;
use fgbudget_wire_meta::ApiError;
use serde_json::{Value, json};

fn positions(args: &Value) -> (usize, usize) {
    let offset = args["offset"].as_u64().unwrap_or(0) as usize;
    let limit = args["limit"].as_u64().unwrap_or(8192).clamp(1, 65536) as usize;
    (offset, limit)
}
pub(super) fn text_page(mut result: Value, args: &Value) -> Result<Value, ApiError> {
    let (offset, limit) = positions(args);
    if let Some(text) = result["text"].as_str() {
        let mut chars = text.chars().skip(offset);
        let page: String = chars.by_ref().take(limit).collect();
        let next = chars.next().map(|_| offset + limit);
        result["text"] = json!(page);
        result["next_offset"] = json!(next);
    }
    Ok(result)
}
pub(super) async fn attachment(
    state: &AppState,
    scope: &BudgetScope,
    id: &str,
    args: &Value,
) -> Result<Value, ApiError> {
    let index = args["index"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| ApiError::invalid("Expected attachment index"))?;
    let (file, bytes) = mail::attachment::content(state, scope, id, index).await?;
    let (offset, limit) = positions(args);
    let start = offset.min(bytes.len());
    let end = (start + limit).min(bytes.len());
    Ok(
        json!({"name":file.name,"content_type":file.content_type,"size":bytes.len(),"offset":start,"next_offset":(end<bytes.len()).then_some(end),"base64":STANDARD.encode(&bytes[start..end])}),
    )
}

pub(super) async fn pdf(
    state: &AppState,
    scope: &BudgetScope,
    actor: &fgbudget_auth::Actor,
    args: &Value,
) -> Result<Value, ApiError> {
    use fgbudget_handlers_reference::{pdf::admit, pdf::extract};
    let (permit, chars) = admit(state, actor, scope)?;
    let bytes = args["base64"]
        .as_str()
        .and_then(|text| STANDARD.decode(text).ok())
        .ok_or_else(|| ApiError::invalid("Expected a base64 PDF"))?;
    text_page(
        super::run::data(extract(permit, bytes, chars).await?)?,
        args,
    )
}
