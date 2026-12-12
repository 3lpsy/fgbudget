use fgbudget_config::Views;
use fgbudget_wire::{AboutData, ViewsData};
use fgbudget_wire_meta::ResponseData;

use super::features::{features, features_data};
use super::locale::locale_data;
use crate::AppState;

fn views_data(views: Views) -> ViewsData {
    ViewsData {
        months_ahead: views.months_ahead,
        average_months: views.average_months,
        report_max_months: views.report_max_months,
    }
}

/// fgbudget's own version, not the Actual release it speaks, whether this is a development
/// server, which optional features are on, how money and dates read and how far the views
/// reach. Public: the web UI asks before a sign-in, so nothing here is more than a page would
/// show anyway.
pub fn handle(state: &AppState) -> ResponseData<AboutData> {
    ResponseData::from_data(AboutData {
        version: state.server_version.to_owned(),
        dev_mode: state.dev_mode,
        features: features_data(&features(state)),
        locale: locale_data(&state.scope.locale),
        views: views_data(state.scope.views),
    })
}
