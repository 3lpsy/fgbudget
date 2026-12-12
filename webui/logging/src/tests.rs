use std::path::Path;

use fgbudget_webui_apiclient::{ApiResponse, Failure, Method};
use sha2::{Digest, Sha256};
use toml::Table;

use crate::report::Report;

/// The loader and the SDK pin are the RUM contract's reviewed copies (v3), shared byte for
/// byte with the other projects that carry it. The fetch script differs from theirs in one
/// place: it has no public registry to fall back on.
const CONTRACT: [(&str, &str); 3] = [
    (
        "src/rum.js",
        "ba329e96523b1b8f26d817313e349f4ac220549fe432452307a85f49648631ff",
    ),
    (
        "rum-sdk.toml",
        "e8471d8af2ecfb71d8fe9d3133cf52e0f2d56fde6a27fd34b412c1bbacfb1a3e",
    ),
    (
        "fetch-rum-sdk.sh",
        "b6b6e179508503cfe624f2331e730fcb0c0fc741fae52dc69a8f1d6974d8074f",
    ),
];
const BUNDLE_SPEC: &str = "../../ci/internal/native/web-bundle.toml";

fn read(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn table(path: &str) -> Table {
    read(path).parse().unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn text<'a>(table: &'a Table, key: &str) -> &'a str {
    table
        .get(key)
        .and_then(|value| value.as_str())
        .unwrap_or_else(|| panic!("no string `{key}`"))
}

#[test]
fn contract_files_keep_their_pins() {
    for (path, pin) in CONTRACT {
        let digest = hex::encode(Sha256::digest(read(path).as_bytes()));
        assert_eq!(digest, pin, "{path} changed; review it and re-pin");
    }
}

/// `just cargo-ui-build` and forge-ci's bundle must ship the same SDK bytes at the same paths.
#[test]
fn the_local_and_forge_ci_bundles_pin_the_same_sdk() {
    // The public snapshot omits the Forge CI bundle definition.
    if !Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ci/internal")
        .is_dir()
    {
        return;
    }
    let local = table("rum-sdk.toml");
    let spec = table(BUNDLE_SPEC);
    let packages = spec["packages"].as_array().expect("[[packages]]");
    let pinned: Vec<&Table> = packages
        .iter()
        .filter_map(|entry| entry.as_table())
        .filter(|entry| text(entry, "package") == text(&local, "package"))
        .collect();
    let [entry] = pinned[..] else {
        panic!("{BUNDLE_SPEC} must pin the SDK exactly once");
    };
    let prefixed = |key: &str| format!("sha256:{}", text(&local, key));
    assert_eq!(text(entry, "version"), text(&local, "version"));
    assert_eq!(text(entry, "tarball_sha256"), prefixed("tarball_sha256"));
    let files = entry["files"].as_table().expect("files");
    for (source, destination, key) in [
        (
            "bundle/openobserve-rum.js",
            "vendor/openobserve-rum.js",
            "bundle_sha256",
        ),
        (
            "LICENSE",
            "vendor/openobserve-rum-LICENSE",
            "license_sha256",
        ),
    ] {
        let file = files[source].as_table().expect(source);
        assert_eq!(text(file, "destination"), destination, "{source}");
        assert_eq!(text(file, "sha256"), prefixed(key), "{source}");
    }
    assert_eq!(
        files.len(),
        2,
        "the bundle ships the SDK and its licence only"
    );
}

#[test]
fn the_loader_is_told_the_path_this_server_serves() {
    let rum = read("src/rum.rs");
    // The bundle path equals the spec's destination, under the page's own origin.
    assert!(rum.contains(r#"const BUNDLE_URL: &str = "/vendor/openobserve-rum.js";"#));
}

/// Monitoring is opt-in by runtime configuration only: no committed file may carry a site, an
/// organization or a token for it.
#[test]
fn no_committed_file_of_the_web_ui_turns_monitoring_on() {
    for path in ["src/rum.rs", "../app/index.html", "../app/bootstrap.js"] {
        let source = read(path);
        for needle in [
            "client_token\":",
            "organization\":",
            "rum_start(\"",
            "O2_RUM.init",
        ] {
            assert!(!source.contains(needle), "{path} holds `{needle}`");
        }
    }
}

/// An error record reaches the bridge with its text, module and place.
#[test]
fn an_error_record_reports_its_message_and_location() {
    let args = format_args!("budget {} failed to load", "b1");
    let record = log::Record::builder()
        .args(args)
        .level(log::Level::Error)
        .target("fgbudget-webui-view-budget")
        .file(Some("webui/view-budget/src/page.rs"))
        .line(Some(42))
        .build();
    let report = Report::logged(&record);
    assert_eq!(report.kind, "local");
    assert_eq!(report.target, "fgbudget_webui_view_budget");
    assert_eq!(report.message, "budget b1 failed to load");
    assert_eq!(
        report.file.as_deref(),
        Some("webui/view-budget/src/page.rs")
    );
    assert_eq!(report.line, Some(42));
}

/// A failed call reaches the bridge as a `server` error with its request and the server's answer.
#[test]
fn a_failed_call_reports_the_request_and_the_answer() {
    let body =
        r#"{"errors":{"request":[{"code":"locked","message":"The budget is being rewritten"}]}}"#;
    let url = "/api/v1/accounts/3f2b8c1e-9d4a-4f6b-8e2a-1c5d7e9f0a1b/close?budget=b1";
    let answer = Ok(ApiResponse {
        status: 409,
        body: body.to_owned(),
    });
    let failure = Failure::of(Method::Post, url, &answer).expect("a failure");
    let report = Report::failed_call(&failure);
    assert_eq!(report.kind, "server");
    assert_eq!(report.target, "fgbudget_webui_apiclient::server");
    assert_eq!(
        report.message,
        format!("POST {url} failed: HTTP 409: The budget is being rewritten")
    );
    assert_eq!(
        serde_json::Value::Object(report.fields),
        serde_json::json!({
            "http_method": "POST",
            "url": url,
            "http_status": 409,
            "server_error_code": "locked",
            "server_error": body,
        })
    );
}

#[test]
fn the_loader_is_told_the_build_revision_only_when_it_is_a_commit_id() {
    let revision = "0123456789abcdef0123456789abcdef01234567";
    let with: serde_json::Value =
        serde_json::from_str(&crate::rum::options(Some(revision)).unwrap()).unwrap();
    assert_eq!(with["source_revision"], revision);
    assert_eq!(with["trace_paths"], serde_json::json!(["/api/v1/"]));
    for refused in [
        None,
        Some("main"),
        Some("0123456789ABCDEF0123456789ABCDEF01234567"),
    ] {
        let without: serde_json::Value =
            serde_json::from_str(&crate::rum::options(refused).unwrap()).unwrap();
        assert!(without.get("source_revision").is_none(), "{refused:?}");
    }
}
