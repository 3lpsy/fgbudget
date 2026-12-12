use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Actor, Body, BudgetScope, EntityId, Query};
use fgbudget_handlers::AppState;
use fgbudget_handlers_mail as mail;
use fgbudget_route_table::{Protocol, Route, Routes};
use fgbudget_wire::api::{MAIL_RULE, MAIL_RULE_MOVE, MAIL_RULES, MAIL_RULES_PAGE, MAIL_RULES_TEST};
use fgbudget_wire::{
    MailRuleData, MailRuleMoveData, MailRuleStoreData, MailRuleTestData, MailRuleTestResultData,
    MailRuleUpdateData, ScopedPageQuery,
};
use fgbudget_wire_meta::CursorPage;

use crate::reply::{Created, Reply, created};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(MAIL_RULES_PAGE, rules_page)
        .post(MAIL_RULES, rule_post)
        .ask(MAIL_RULES_TEST, rule_test)
        .read(MAIL_RULE, rule_get)
        .patch(MAIL_RULE, rule_patch)
        .delete(MAIL_RULE, rule_delete)
        .post(MAIL_RULE_MOVE, rule_move)
        .done()
}

/// GET /mail/rules/page?size=&after=
async fn rules_page(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<ScopedPageQuery>,
) -> Reply<CursorPage<MailRuleData>> {
    Ok(Json(
        mail::rules::page::handle(&state, &scope, query).await?,
    ))
}

/// POST /mail/rules
async fn rule_post(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Body(data): Body<MailRuleStoreData>,
) -> Created<MailRuleData> {
    created(mail::rules::post::handle(&state, &actor, &scope, data).await?)
}

/// POST /mail/rules/test
async fn rule_test(
    State(state): State<AppState>,
    scope: BudgetScope,
    Body(data): Body<MailRuleTestData>,
) -> Reply<MailRuleTestResultData> {
    Ok(Json(mail::rules::test::handle(&state, &scope, data).await?))
}

/// GET /mail/rules/{id}
async fn rule_get(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<MailRuleData> {
    Ok(Json(mail::rules::get::handle(&state, &scope, &id).await?))
}

/// PATCH /mail/rules/{id}
async fn rule_patch(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<MailRuleUpdateData>,
) -> Reply<MailRuleData> {
    Ok(Json(
        mail::rules::patch::handle(&state, &actor, &scope, &id, data).await?,
    ))
}

/// DELETE /mail/rules/{id}
async fn rule_delete(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<()> {
    Ok(Json(
        mail::rules::delete::handle(&state, &actor, &scope, &id).await?,
    ))
}

/// POST /mail/rules/{id}/move
async fn rule_move(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<MailRuleMoveData>,
) -> Reply<()> {
    Ok(Json(
        mail::rules::moved::handle(&state, &actor, &scope, &id, data).await?,
    ))
}
