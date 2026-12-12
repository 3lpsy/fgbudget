use dioxus::prelude::*;
use fgbudget_webui_model::{Month, Views};

use crate::api::use_api;

/// The server's bounds of the budget and report views, as the frame provides them. Outside
/// the frame, the defaults.
pub fn use_views() -> Views {
    try_use_context::<Views>().unwrap_or_default()
}

/// The last month a budget month may be asked for: `months_ahead` past today's.
pub fn use_last_month() -> Month {
    let ahead = use_views().months_ahead;
    let today = use_api().clock().today.month();
    today.plus(i32::try_from(ahead.min(1_200)).unwrap_or(1_200))
}
