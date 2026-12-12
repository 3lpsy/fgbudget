//! Start the opt-in loader for the signed-in browser from `GET /api/v1/rum-config`, report the
//! app's errors to it and revoke consent when its session ends.

// The bindings `#[wasm_bindgen]` writes for the loader are unsafe code.
#![allow(unsafe_code)]

use dioxus::prelude::*;
use fgbudget_webui_apiclient::{Failure, on_failure};
use fgbudget_webui_model::Rum;
use fgbudget_webui_provider_backend::{SessionState, use_api};
use wasm_bindgen::prelude::*;

use crate::report::Report;

#[wasm_bindgen(module = "/src/rum.js")]
extern "C" {
    fn rum_start(config: JsValue, bundle_url: &str, options: JsValue);
    fn rum_set_user(id: &str);
    fn rum_clear_user();
    fn rum_report_error(
        kind: &str,
        target: &str,
        message: &str,
        fields: &str,
        file: &str,
        line: u32,
        column: u32,
    ) -> bool;
}

/// The build fetches the pinned SDK here, clear of the relay.
const BUNDLE_URL: &str = "/vendor/openobserve-rum.js";
/// The API's long-lived calls, traced prefix and the route templates errors group by.
const OPTIONS: &str = include_str!("rum-options.json");

pub fn use_rum() {
    let api = use_api();
    let account = use_memo(move || match api.session() {
        SessionState::SignedIn(session) => Some(session.user.id),
        _ => None,
    });
    use_resource(move || {
        let user = account();
        rum_clear_user();
        async move {
            let user = user?;
            let rum = api.backend().rum_config().await.ok()?.rum?;
            // A response from a previous sign-in cannot start collection for its successor.
            if account.peek().as_ref() != Some(&user) {
                return None;
            }
            start(&rum, &user)
        }
    });
}

fn start(rum: &Rum, user: &str) -> Option<()> {
    let window = web_sys::window()?;
    if !window.is_secure_context() {
        return None;
    }
    let config = js_sys::JSON::parse(&serde_json::to_string(rum).ok()?).ok()?;
    let options = js_sys::JSON::parse(&options(
        option_env!("FGBUDGET_SOURCE_REVISION").or(option_env!("FORGE_CI_SOURCE_REVISION")),
    )?)
    .ok()?;
    rum_start(config, BUNDLE_URL, options);
    rum_set_user(user);
    on_failure(report_failure);
    Some(())
}

fn report_failure(failure: &Failure) {
    report(&Report::failed_call(failure));
}

/// Hands one error to the loader, which drops it unless monitoring is on for this session and
/// redacts credentials before it leaves the page.
pub(crate) fn report(report: &Report) {
    rum_report_error(
        report.kind,
        &report.target,
        &report.message,
        &serde_json::Value::Object(report.fields.clone()).to_string(),
        report.file.as_deref().unwrap_or_default(),
        report.line.unwrap_or_default(),
        report.column.unwrap_or_default(),
    );
}

/// The loader's options with the commit this UI was built from, when the build named one.
pub(crate) fn options(revision: Option<&str>) -> Option<String> {
    let mut options: serde_json::Value = serde_json::from_str(OPTIONS).ok()?;
    let revision = revision.filter(|value| {
        value.len() == 40
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    });
    if let Some(revision) = revision {
        options["source_revision"] = revision.into();
    }
    Some(options.to_string())
}
