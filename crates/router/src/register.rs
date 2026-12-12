use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware::{from_fn, from_fn_with_state};
use fgbudget_handlers::AppState;
use fgbudget_route_table::{Protocol, Route};
use fgbudget_wire::api::PREFIX;
use tower::limit::GlobalConcurrencyLimitLayer;

use crate::deadline::{self, Deadline};
use crate::guard::{self, Guard};
use crate::request_log::RequestLog;
use crate::{delivery, not_found, panics, request_log};

/// A route's handler behind the guard its `access` asks for and inside its time limit.
/// `route_layer` leaves the method fallback alone, so two methods of one path still merge.
fn guarded(route: Route, state: &AppState) -> axum::routing::MethodRouter<AppState> {
    let deadline = Deadline::of(&state.http, route.pace, route.protocol);
    // Set inside the router's own limit, so the route's replaces it for this route only.
    let handler = match route.body_limit {
        Some(bytes) => route.handler.layer(DefaultBodyLimit::max(bytes)),
        None => route.handler,
    };
    let handler = match route.access {
        None => handler,
        Some(access) => {
            let guard = Guard {
                authenticator: state.authenticator.clone(),
                access,
                max_body_bytes: state.http.max_json_body_bytes,
                cookie: state.session_cookie.clone(),
            };
            match route.protocol {
                Protocol::Actual => handler.route_layer(from_fn_with_state(guard, guard::actual)),
                Protocol::Api => handler.route_layer(from_fn_with_state(guard, guard::api)),
                Protocol::Mcp => handler.route_layer(from_fn_with_state(state.clone(), guard::mcp)),
            }
        }
    };
    // Outside the guard: reading a slow body counts against the limit too.
    handler.route_layer(from_fn_with_state(deadline, deadline::enforce))
}

/// Every route there is: the Actual protocol's, fgbudget's own API, then the MCP endpoint. The
/// router is built from this table and nothing else, so a test that walks it has seen them all.
pub fn routes() -> Vec<Route> {
    let mut routes = fgbudget_actual_routes::routes();
    routes.extend(fgbudget_routes::routes());
    routes.extend(fgbudget_assistant_routes::routes());
    routes.extend(fgbudget_mcp::routes());
    routes
}

/// Every route with its middleware. Layers run bottom to top: at most
/// `http.max_concurrent_requests` are let in, the front's correlation headers are judged,
/// then the trace span and the log span open, so both see every answer, a refusal's and a
/// panic's included. No route is reachable except through `guarded`.
pub fn router(state: AppState) -> Router {
    let http = state.http;
    let mut actual = Router::new();
    let mut api = Router::new().fallback(not_found::api_not_found);
    for route in routes() {
        let (path, protocol) = (route.path, route.protocol);
        let handler = guarded(route, &state);
        match protocol {
            // Express matches a path with or without its trailing slash, and clients use both.
            Protocol::Actual => {
                actual = actual
                    .route(path, handler.clone())
                    .route(&format!("{path}/"), handler);
            }
            Protocol::Api => api = api.route(path, handler),
            // One path, no trailing-slash twin; any other method is 405 with `Allow`.
            Protocol::Mcp => actual = actual.route(path, handler),
        }
    }
    // A known path asked with a method it has no route for is the API's own 404 too, not a bare 405.
    let api = api.method_not_allowed_fallback(not_found::api_not_found);
    let routed = actual
        .nest(PREFIX, api)
        .layer(DefaultBodyLimit::max(http.max_json_body_bytes))
        .layer(from_fn(panics::catch_panics))
        .layer(from_fn(delivery::no_store));
    delivery::compressed(routed, &http)
        .layer(from_fn_with_state(
            RequestLog {
                slow_request_ms: state.observe.slow_request_ms,
            },
            request_log::log_requests,
        ))
        .layer(from_fn_with_state(
            state.observe.tracing_enabled,
            fgbudget_telemetry::trace_request,
        ))
        .layer(from_fn(request_log::trust_front_only))
        .layer(GlobalConcurrencyLimitLayer::new(
            http.max_concurrent_requests,
        ))
        .with_state(state)
}
