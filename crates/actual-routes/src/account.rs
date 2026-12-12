use fgbudget_handlers_actual::account::{
    bootstrap, change_password, login, login_methods, needs_bootstrap, validate,
};

use fgbudget_route_table::{Protocol, Route, Routes};

/// Upstream's `/account` group. Signing in starts here, so its first four routes are public.
pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Actual)
        .public_get("/account/needs-bootstrap", needs_bootstrap::get)
        .public_post("/account/bootstrap", bootstrap::post)
        .public_get("/account/login-methods", login_methods::get)
        .public_post("/account/login", login::post)
        .post("/account/change-password", change_password::post)
        .read("/account/validate", validate::get)
        .done()
}
