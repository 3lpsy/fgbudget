use fgbudget_config::Rum;
use fgbudget_wire::{RumConfigData, UiRum};
use fgbudget_wire_meta::ResponseData;

use crate::AppState;

/// The browser monitoring settings for a signed-in page, `rum: null` while monitoring is off.
/// The route requires a session or key, so an anonymous caller never reads the client token.
pub fn handle(state: &AppState) -> ResponseData<RumConfigData> {
    let rum = state.observe.rum.as_ref().map(|rum| {
        ui_rum(
            rum,
            state.server_version,
            state.observe.tracing_enabled,
            source_revision(
                option_env!("FGBUDGET_SOURCE_REVISION").or(option_env!("FORGE_CI_SOURCE_REVISION")),
            ),
        )
    });
    ResponseData::from_data(RumConfigData { rum })
}

fn ui_rum(rum: &Rum, version: &str, tracing_enabled: bool, revision: Option<&str>) -> UiRum {
    UiRum {
        site: rum.site.clone(),
        organization: rum.organization.clone(),
        client_token: rum.client_token.clone(),
        service: rum.service.clone(),
        env: rum.env.clone(),
        version: version.to_owned(),
        session_sample_rate: rum.session_sample_rate,
        tracing_enabled,
        source_revision: revision.map(str::to_owned),
    }
}

/// Only a full lowercase commit id; the page's loader refuses anything else.
fn source_revision(value: Option<&'static str>) -> Option<&'static str> {
    value.filter(|value| {
        value.len() == 40
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}
