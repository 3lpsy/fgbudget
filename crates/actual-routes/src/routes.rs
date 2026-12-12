use fgbudget_route_table::Route;

use crate::{account, admin, info, openid, sync};

/// Every route an Actual client calls. The router serves them at the root, in this order.
pub fn routes() -> Vec<Route> {
    let groups = [
        info::routes(),
        account::routes(),
        openid::routes(),
        admin::routes(),
        sync::routes(),
    ];
    groups.into_iter().flatten().collect()
}
