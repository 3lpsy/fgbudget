//! The app's own errors as the loader's `rum_report_error` takes them.
// Only the browser build installs the hooks that make these.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use std::panic::PanicHookInfo;

use fgbudget_webui_apiclient::Failure;
use serde_json::{Map, Value};

/// One error: its kind (`local`, `server`, `transport`, `panic`), the module or reporter it
/// comes from, its real message, the bridge's fields and where it happened.
#[derive(Debug, PartialEq)]
pub(crate) struct Report {
    pub kind: &'static str,
    pub target: String,
    pub message: String,
    pub fields: Map<String, Value>,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

impl Report {
    /// A panic: its message and where it happened.
    pub(crate) fn panic(info: &PanicHookInfo<'_>) -> Self {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|text| (*text).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".to_owned());
        let location = info.location();
        Self {
            kind: "panic",
            target: "panic".to_owned(),
            message,
            fields: Map::new(),
            file: location.map(|at| at.file().to_owned()),
            line: location.map(|at| at.line()),
            column: location.map(|at| at.column()),
        }
    }

    /// An `error!` record: its text, the module that logged it and where.
    pub(crate) fn logged(record: &log::Record<'_>) -> Self {
        Self {
            kind: "local",
            target: record.target().replace('-', "_"),
            message: record.args().to_string(),
            fields: Map::new(),
            file: record.file().map(str::to_owned),
            line: record.line(),
            column: None,
        }
    }

    /// A failed API call, with its request and the server's answer as fields.
    pub(crate) fn failed_call(failure: &Failure) -> Self {
        let mut fields = Map::new();
        fields.insert("http_method".into(), failure.http_method.into());
        fields.insert("url".into(), failure.url.clone().into());
        if let Some(status) = failure.http_status {
            fields.insert("http_status".into(), status.into());
        }
        if let Some(code) = &failure.server_error_code {
            fields.insert("server_error_code".into(), code.clone().into());
        }
        if let Some(body) = &failure.server_error {
            fields.insert("server_error".into(), body.clone().into());
        }
        Self {
            kind: failure.error_kind,
            target: format!("fgbudget_webui_apiclient::{}", failure.error_kind),
            message: format!(
                "{} {} failed: {}",
                failure.http_method, failure.url, failure.message
            ),
            fields,
            file: None,
            line: None,
            column: None,
        }
    }
}
