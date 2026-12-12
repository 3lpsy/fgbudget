use fgbudget_handlers_actual::openid::{callback, config, fixed};

use fgbudget_route_table::{Protocol, Route, Routes};

/// Upstream's `/openid` group. The callback is public: the provider sends the browser to it.
pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Actual)
        .public_get("/openid/callback", callback::get)
        .public_post("/openid/config", config::post)
        .post("/openid/enable", fixed::post)
        .post("/openid/disable", fixed::post)
        .done()
}
