use axum::Json;
use axum::extract::State;
use axum::http::header::{CACHE_CONTROL, SET_COOKIE};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use fgbudget_extractors::{Actor, Body, ClientAddress};
use fgbudget_handlers::AppState;
use fgbudget_handlers::session;
use fgbudget_handlers_actual::openid::{BeginError, begin_for_web};
use fgbudget_wire::api::{BUDGETS, SESSION, SESSION_COOKIE, SIGN_IN, SIGN_OUT};
use fgbudget_wire::{BudgetData, BudgetStoreData, SessionData, SignInData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::reply::{Created, Reply, created};
use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(SESSION, get)
        .read(BUDGETS, budgets)
        .post(BUDGETS, post_budget)
        .public_post(SIGN_IN, sign_in)
        .public_post(SESSION_COOKIE, cookie)
        .post(SIGN_OUT, sign_out)
        .done()
}

/// GET /session
async fn get(State(state): State<AppState>, actor: Actor) -> Reply<SessionData> {
    let answer = session::get::handle(&state.db, &actor, &state.scope).await?;
    Ok(Json(answer))
}

/// GET /budgets
async fn budgets(State(state): State<AppState>, actor: Actor) -> Reply<Vec<BudgetData>> {
    let answer = session::budgets::handle(&state.db, &actor, &state.scope).await?;
    Ok(Json(answer))
}

/// POST /budgets
async fn post_budget(
    State(state): State<AppState>,
    actor: Actor,
    Body(data): Body<BudgetStoreData>,
) -> Created<BudgetData> {
    let (db, budgets) = (&state.db, &state.budgets);
    created(session::post_budget::handle(db, budgets, &actor, &state.scope, data).await?)
}

type SignIn = (
    [(axum::http::HeaderName, &'static str); 1],
    Json<ResponseData<SignInData>>,
);

/// POST /sign-in. Public and rate limited: the first step of the one OpenID flow, returning
/// to this server's own origin, where the web UI picks the token up.
async fn sign_in(
    State(state): State<AppState>,
    ClientAddress(client): ClientAddress,
) -> Result<SignIn, ApiError> {
    let url = begin_for_web(&state, client).await.map_err(|error| {
        let down = "Sign-in is not available on this server right now";
        match error {
            BeginError::NotConfigured | BeginError::Provider => ApiError::unavailable(down),
            BeginError::RateLimited => ApiError::rate_limited("Too many attempts; try again later"),
            BeginError::InvalidReturnUrl | BeginError::Internal => {
                ApiError::panic("Internal server error")
            }
        }
    })?;
    let data = SignInData {
        authorization_url: url,
    };
    Ok((
        [(CACHE_CONTROL, "no-store")],
        Json(ResponseData::from_data(data)),
    ))
}

/// One `Set-Cookie` on an answer.
type Cookie = [(HeaderName, HeaderValue); 1];

/// POST /session/cookie. Public in the table because the credential is its input: the
/// handler judges the token in the headers itself and answers 204 with the cookie.
async fn cookie(
    State(state): State<AppState>,
    ClientAddress(client): ClientAddress,
    headers: HeaderMap,
) -> Result<(StatusCode, Cookie), ApiError> {
    let (authenticator, cookie) = (&state.authenticator, &state.session_cookie);
    let set = session::cookie::handle(authenticator, cookie, &headers, client).await?;
    Ok((StatusCode::NO_CONTENT, [(SET_COOKIE, set)]))
}

/// POST /sign-out. The cookie is taken back whatever the answer: the browser is signed out.
async fn sign_out(State(state): State<AppState>, actor: Actor) -> (Cookie, Reply<()>) {
    let answer = session::sign_out::handle(&state.sign_in.sessions, &actor).await;
    let clear = [(SET_COOKIE, state.session_cookie.clear())];
    (clear, answer.map(Json))
}
