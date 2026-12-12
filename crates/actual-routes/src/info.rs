use fgbudget_handlers_actual::info;

use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Actual)
        .public_get("/info", info::get)
        .done()
}
