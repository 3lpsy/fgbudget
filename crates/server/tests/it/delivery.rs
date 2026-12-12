use axum::Router;
use axum::body::Body;
use axum::http::header::{
    ACCEPT_ENCODING, CACHE_CONTROL, CONTENT_ENCODING, ETAG, IF_NONE_MATCH, VARY,
};
use axum::http::{HeaderMap, Request, StatusCode};
use fgbudget_config::Http;
use fgbudget_handlers::{AppState, SignInSettings};
use fgbudget_handlers_proposals::Filing;
use std::sync::Arc;
use tower::ServiceExt;

struct Answer {
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Answer {
    fn header(&self, name: axum::http::HeaderName) -> &str {
        self.headers
            .get(name)
            .map_or("", |value| value.to_str().unwrap())
    }
}

async fn get(app: &Router, path: &str, headers: &[(axum::http::HeaderName, &str)]) -> Answer {
    let mut request = Request::get(path);
    for (name, value) in headers {
        request = request.header(name, *value);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (status, headers) = (response.status(), response.headers().clone());
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    Answer {
        status,
        headers,
        body: body.to_vec(),
    }
}

/// The app over a bundle on disk: a page, a script worth compressing and a small image.
async fn served(http: Http) -> (Router, tempfile::TempDir, tempfile::TempDir, String) {
    let ui = tempfile::tempdir().unwrap();
    let script = "console.log('an invented line of the bundle');\n".repeat(200);
    std::fs::write(ui.path().join("index.html"), "<title>fgbudget</title>").unwrap();
    std::fs::write(ui.path().join("fgbudget.js"), &script).unwrap();
    std::fs::write(ui.path().join("icon.png"), vec![7_u8; 4096]).unwrap();
    let data = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&data.path().join("server.db"))
        .await
        .unwrap();
    let state = AppState::new(
        env!("CARGO_PKG_VERSION"),
        "26.10.0",
        db,
        data.path(),
        SignInSettings::default(),
        Arc::new(Filing),
    );
    let app = fgbudget_server::app(state.with_http(http), Some(ui.path().to_owned()));
    (app, ui, data, script)
}

#[tokio::test]
async fn delivery_a_bundle_file_is_compressed_for_a_client_that_reads_it_and_never_an_image() {
    let (app, _ui, _data, script) = served(Http::default()).await;
    let reads = |coding: &'static str| [(ACCEPT_ENCODING, coding)];

    let plain = get(&app, "/fgbudget.js", &[]).await;
    assert_eq!(plain.status, StatusCode::OK);
    assert_eq!(plain.header(CONTENT_ENCODING), "");
    assert_eq!(plain.body, script.as_bytes());
    assert_eq!(plain.header(CACHE_CONTROL), "no-cache");
    assert_eq!(plain.header(VARY), "accept-encoding");

    for coding in ["gzip", "br"] {
        let coded = get(&app, "/fgbudget.js", &reads(coding)).await;
        assert_eq!(coded.header(CONTENT_ENCODING), coding);
        assert!(coded.body.len() < script.len() / 4, "{coding}");
        assert_eq!(coded.header(ETAG), plain.header(ETAG));
    }
    // Already compressed, and below the minimum: both are sent as they are.
    let image = get(&app, "/icon.png", &reads("gzip, br")).await;
    assert_eq!(image.header(CONTENT_ENCODING), "");
    assert_eq!(image.body.len(), 4096);
    let page = get(&app, "/", &reads("gzip, br")).await;
    assert_eq!(page.header(CONTENT_ENCODING), "");
    assert_eq!(page.body, b"<title>fgbudget</title>");
}

#[tokio::test]
async fn delivery_a_bundle_file_revalidates_to_304_until_its_bytes_change() {
    let (app, ui, _data, _) = served(Http::default()).await;
    let first = get(&app, "/fgbudget.js", &[]).await;
    let etag = first.header(ETAG).to_owned();
    assert!(etag.starts_with("W/\"") && etag.len() > 30, "{etag}");

    let again = get(&app, "/fgbudget.js", &[(IF_NONE_MATCH, etag.as_str())]).await;
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert!(again.body.is_empty());
    assert_eq!(again.header(ETAG), etag);
    assert_eq!(again.header(CACHE_CONTROL), "no-cache");

    // The page for a client route is a file like any other: it always revalidates.
    let page = get(&app, "/budget/2026-11", &[]).await;
    assert_eq!(page.header(CACHE_CONTROL), "no-cache");
    let held = [(IF_NONE_MATCH, page.header(ETAG))];
    assert_eq!(
        get(&app, "/accounts", &held).await.status,
        StatusCode::NOT_MODIFIED
    );

    std::fs::write(ui.path().join("fgbudget.js"), "// a new build").unwrap();
    let changed = get(&app, "/fgbudget.js", &[(IF_NONE_MATCH, etag.as_str())]).await;
    assert_eq!(changed.status, StatusCode::OK);
    assert_eq!(changed.body, b"// a new build");
    assert_ne!(changed.header(ETAG), etag);
}

#[tokio::test]
async fn delivery_api_json_is_compressed_above_the_minimum_and_never_stored() {
    let every = Http {
        compression_min_bytes: 0,
        ..Http::default()
    };
    let (app, _ui, _data, _) = served(every).await;
    let reads = [(ACCEPT_ENCODING, "gzip")];
    for path in ["/api/v1/about", "/info", "/api/v1/no-such-endpoint"] {
        let plain = get(&app, path, &[]).await;
        assert_eq!(plain.header(CONTENT_ENCODING), "", "{path}");
        assert_eq!(plain.header(CACHE_CONTROL), "no-store", "{path}");
        assert!(serde_json::from_slice::<serde_json::Value>(&plain.body).is_ok());
        let coded = get(&app, path, &reads).await;
        assert_eq!(coded.header(CONTENT_ENCODING), "gzip", "{path}");
        assert_eq!(coded.header(CACHE_CONTROL), "no-store", "{path}");
        assert_eq!(coded.status, plain.status, "{path}");
    }

    // The default minimum leaves a small answer alone; switched off, nothing is compressed.
    let (app, _ui, _data, script) = served(Http::default()).await;
    let small = get(&app, "/api/v1/about", &reads).await;
    assert_eq!(small.header(CONTENT_ENCODING), "");
    let off = Http {
        compression: false,
        compression_min_bytes: 0,
        ..Http::default()
    };
    let (app, _ui, _data, _) = served(off).await;
    for path in ["/api/v1/about", "/fgbudget.js"] {
        let answer = get(&app, path, &reads).await;
        assert_eq!(answer.header(CONTENT_ENCODING), "", "{path}");
    }
    assert_eq!(
        get(&app, "/fgbudget.js", &reads).await.body,
        script.as_bytes()
    );
}
