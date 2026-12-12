//! Browser monitoring on the real backend, switched on as a deployment does: a signed-in page
//! reads `/rum-config`, loads the pinned SDK and posts its batches to the `/rum/` relay, here a
//! stub that keeps them. What reached the relay must name the account, carry what identifies a
//! bug and hold no credential.
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::http::StatusCode;
use axum::routing::{get, post};
use fgbudget_config::{Config, Overrides};
use fgbudget_e2e::{
    App, DESKTOP, IGNORE_CERTIFICATE_ERRORS, Outcome, Reader, TlsFront, ensure, real_ui_dir, same,
    skip,
};
use fgbudget_server::{app, mint_dev_session, served_state};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;

/// `bundle_sha256` of the SDK in `ci/internal/native/web-bundle.toml`.
const BUNDLE_SHA256: &str = "72c8f7bb523c4c5d00273dd0817e583d53b813178c65f4afa8d524d31b2bfb81";
const STEP: Duration = Duration::from_secs(30);

/// What the relay stub was sent: each request's path and its newline-separated events.
type Relayed = Arc<Mutex<Vec<(String, String)>>>;

fn config(data: &std::path::Path) -> Config {
    let file = data.join("config.toml");
    std::fs::write(
        &file,
        "dev_mode = true\n[ui.rum]\nenabled = true\norganization = \"example\"\n\
         client_token = \"fixture-token\"\nenv = \"test\"\n",
    )
    .unwrap();
    let args = Overrides {
        config: Some(file),
        data_dir: Some(data.to_owned()),
        ..Overrides::default()
    };
    fgbudget_config::load(args, |_| None).unwrap()
}

/// The server as `serve` wires it, with the relay stub beside it and a route the journey
/// makes fail on purpose. Returns its plain origin, the relay's record and the server task.
async fn serve(config: &Config, ui_dir: &std::path::Path) -> (SocketAddr, Relayed) {
    let (state, _worker) = served_state(config).await.unwrap();
    let relayed = Relayed::default();
    let kept = relayed.clone();
    let stub = Router::new()
        .route(
            "/rum/{*rest}",
            post(move |uri: axum::http::Uri, body: String| async move {
                kept.lock().unwrap().push((uri.path().to_owned(), body));
                StatusCode::ACCEPTED
            }),
        )
        .route(
            "/journey/probe",
            get(|| async { StatusCode::SERVICE_UNAVAILABLE }),
        );
    let router = stub.merge(app(state, Some(ui_dir.to_owned())));
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let service = router.into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, service).await.unwrap() });
    (address, relayed)
}

/// A loopback client that never asks a proxy.
fn client() -> reqwest::Client {
    reqwest::Client::builder().no_proxy().build().unwrap()
}

/// The SDK file is served from the page's own origin, byte for byte the pinned release.
async fn sdk_is_served(plain: &str) -> Outcome {
    let response = client()
        .get(format!("{plain}/vendor/openobserve-rum.js"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    same(response.status().as_u16(), 200, "the SDK's status")?;
    let body = response.bytes().await.map_err(|e| e.to_string())?;
    same(
        hex::encode(Sha256::digest(&body)),
        BUNDLE_SHA256.to_owned(),
        "the SDK's SHA-256",
    )
}

/// `/rum-config` refuses an anonymous caller and tells a signed-in one the settings.
async fn config_is_signed_in_only(plain: &str, reader: &Reader) -> Outcome {
    let anonymous = client()
        .get(format!("{plain}/api/v1/rum-config"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    same(anonymous.status().as_u16(), 401, "an anonymous rum-config")?;
    let rum = reader.get("/rum-config").await?;
    same(
        rum["rum"]["organization"].clone(),
        json!("example"),
        "rum-config's organization",
    )
}

/// A press the browser makes itself, so the SDK takes it for a person's.
async fn trusted_click(app: &App, selector: &str) -> Outcome {
    let script = format!(
        "(() => {{ const r = document.querySelector({}).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }})()",
        json!(selector)
    );
    let at = app.page().evaluate(&script).await?;
    for kind in ["mousePressed", "mouseReleased"] {
        let event =
            json!({ "type": kind, "x": at[0], "y": at[1], "button": "left", "clickCount": 1 });
        app.page().cdp("Input.dispatchMouseEvent", event).await?;
    }
    Ok(())
}

/// Hides the page so the SDK sends what it holds now rather than on its timer. The SDK
/// ignores a script's events unless they carry its marker.
const FLUSH: &str = r#"(() => {
  Object.defineProperty(document, "visibilityState", { configurable: true, get: () => "hidden" });
  const hidden = new Event("visibilitychange", { bubbles: true });
  hidden.__ooIsTrusted = true;
  document.dispatchEvent(hidden);
  return true;
})()"#;

fn events(relayed: &Relayed) -> (String, Vec<Value>) {
    let batches = relayed.lock().unwrap();
    let text: Vec<&str> = batches.iter().map(|(_, body)| body.as_str()).collect();
    let text = text.join("\n");
    let events = text
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    (text, events)
}

fn is_failed_probe(event: &Value) -> bool {
    event["type"] == "resource"
        && event["resource"]["status_code"] == 503
        && event["resource"]["url"]
            .as_str()
            .is_some_and(|url| url.contains("/journey/probe?q=oats&access_token=[redacted]"))
}

fn is_complete(events: &[Value]) -> bool {
    let is_probe_click = |e: &Value| e.pointer("/action/target/name") == Some(&json!("probe text"));
    events.iter().any(is_failed_probe)
        && events.iter().any(|e| e["type"] == "error")
        && events.iter().any(is_probe_click)
}

async fn journey(app: &App, relayed: &Relayed, session: &str, user: &str) -> Outcome {
    let page = app.page();
    page.load(
        &format!("/#token={session}"),
        "document.querySelector('main.gate #first-budget')",
    )
    .await?;
    page.wait(
        "Boolean(window.O2_RUM && window.O2_RUM.getInternalContext && window.O2_RUM.getInternalContext())",
        "the SDK starts for the signed-in account",
    )
    .await?;
    page.wait(
        "performance.getEntriesByType('resource').some(e => new URL(e.name).pathname === '/api/v1/rum-config')",
        "the page read /rum-config",
    )
    .await?;
    // Styled through CSSOM: the page's `style-src 'self'` blocks an inline style attribute.
    page.evaluate(
        r#"(() => {
          const probe = document.createElement("p");
          probe.id = "rum-probe";
          probe.textContent = "probe text";
          Object.assign(probe.style, { position: "fixed", top: "0", left: "0", zIndex: "99999", padding: "8px" });
          document.body.append(probe);
          return true;
        })()"#,
    )
    .await?;
    trusted_click(app, "#rum-probe").await?;
    app.expect_refusal("/journey/probe", 503);
    // A failed call, a view and an uncaught error, each with an ordinary query value and a
    // credential. A dispatched error stands for a throw, which WebDriver would mute.
    page.evaluate(
        r#"(() => {
          history.pushState({}, "", location.pathname + "?q=oats&token=secret-view");
          fetch("/journey/probe?q=oats&access_token=secret-fetch").then((r) => r.text());
          const error = new Error("lookup failed for /api/v1/payees?q=oats&token=secret-error");
          setTimeout(() => window.dispatchEvent(new ErrorEvent("error", { error, message: error.message })), 0);
          return true;
        })()"#,
    )
    .await?;
    let deadline = tokio::time::Instant::now() + STEP;
    let (text, events) = loop {
        page.evaluate(FLUSH).await?;
        tokio::time::sleep(Duration::from_millis(500)).await;
        let (text, events) = events(relayed);
        if is_complete(&events) || tokio::time::Instant::now() >= deadline {
            break (text, events);
        }
    };
    let paths: Vec<String> = relayed
        .lock()
        .unwrap()
        .iter()
        .map(|(p, _)| p.clone())
        .collect();
    ensure(
        !paths.is_empty() && paths.iter().all(|p| p == "/rum/v1/example/rum"),
        &format!("the relay was posted at {paths:?}"),
    )?;
    ensure(
        !text.contains("secret-"),
        &format!("a credential reached the relay:\n{text}"),
    )?;
    for kind in ["view", "action", "resource", "error"] {
        let found = events.iter().any(|e| e["type"] == kind);
        ensure(
            found,
            &format!("no {kind} event reached the relay:\n{text}"),
        )?;
    }
    ensure(
        events.iter().any(is_failed_probe),
        &format!("no failed call:\n{text}"),
    )?;
    ensure(
        text.contains("q=oats"),
        &format!("an ordinary query value was lost:\n{text}"),
    )?;
    let has_message = |e: &Value| {
        e["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("lookup failed for /api/v1/payees?q=oats"))
    };
    ensure(
        events.iter().any(has_message),
        &format!("the error lost its message:\n{text}"),
    )?;
    for event in events.iter().filter(|e| e.get("usr").is_some()) {
        same(
            event["usr"].clone(),
            json!({ "id": user }),
            "the account events name",
        )?;
    }
    ensure(
        events.iter().any(|e| e.get("usr").is_some()),
        &format!("no event names the account:\n{text}"),
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn a_signed_in_page_sends_scrubbed_monitoring_through_the_relay() {
    let Some(ui_dir) = real_ui_dir() else {
        skip("no web UI bundle (dist/app/, dist/ or FGBUDGET_E2E_LIVE_UI_DIR)");
        return;
    };
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path());
    let (address, relayed) = serve(&config, &ui_dir).await;
    let plain = format!("http://{address}");
    let front = TlsFront::start(address).await;
    let session = mint_dev_session(&config, "ada").await.unwrap();
    let reader = Reader::new(&plain, session.clone());
    let told = async {
        sdk_is_served(&plain).await?;
        config_is_signed_in_only(&plain, &reader).await?;
        let user = reader.get("/session").await?["user"]["id"].clone();
        let user = user.as_str().ok_or("the session names no user")?.to_owned();
        Ok::<_, String>(user)
    }
    .await;
    let user = told.unwrap_or_else(|error| panic!("{error}"));
    let Some(app) = App::over_with(&front.origin, DESKTOP, &[IGNORE_CERTIFICATE_ERRORS]).await
    else {
        return;
    };
    let told = journey(&app, &relayed, &session, &user).await;
    app.finish(told).await;
}
