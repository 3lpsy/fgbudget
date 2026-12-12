use fgbudget_handlers_actual::admin::access::{candidates, grant, revoke, transfer};
use fgbudget_handlers_actual::admin::{access, owner_created, users};

use fgbudget_route_table::{Protocol, Route, Routes};

/// Upstream's `/admin` group: users, and who may open a file.
pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Actual)
        .public_get("/admin/owner-created", owner_created::get)
        .read("/admin/users", users::list::get)
        .post("/admin/users", users::create::post)
        .patch("/admin/users", users::update::patch)
        .delete("/admin/users", users::delete::delete)
        .read("/admin/access", access::list::get)
        .post("/admin/access", grant::post)
        .delete("/admin/access", revoke::delete)
        .read("/admin/access/users", candidates::get)
        .post("/admin/access/transfer-ownership", transfer::post)
        .done()
}
