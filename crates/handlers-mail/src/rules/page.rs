use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::paging::Paging;
use fgbudget_mail::list_rules;
use fgbudget_wire::{MailRuleData, ScopedPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, ResponseData};

use super::data::rule_data;
use crate::{data::mail_error, data::service};

// Positions sort as text once padded.
fn key(position: u32) -> String {
    format!("{position:010}")
}

/// One page of a budget's mail rules in the order they are tried. Empty while mail is off.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    query: ScopedPageQuery,
) -> Result<ResponseData<CursorPage<MailRuleData>>, ApiError> {
    let paging = Paging::of(&state.pages, query.size, query.after.as_deref())?;
    if service(state).is_none() {
        return Ok(ResponseData::from_data(CursorPage {
            items: Vec::new(),
            next: None,
        }));
    }
    let mut rules = list_rules(&state.db, &scope.file().id)
        .await
        .map_err(mail_error)?;
    if let Some(after) = &paging.after {
        rules.retain(|rule| {
            (key(rule.position), rule.id.as_str()) > (after.key.clone(), after.id.as_str())
        });
    }
    let size = paging.size as usize;
    let next = (rules.len() > size)
        .then(|| rules.get(size.saturating_sub(1)))
        .flatten()
        .map(|rule| Cursor::new(key(rule.position), rule.id.clone()).encode());
    rules.truncate(size);
    Ok(ResponseData::from_data(CursorPage {
        items: rules.into_iter().map(rule_data).collect(),
        next,
    }))
}
