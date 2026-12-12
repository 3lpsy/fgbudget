use super::file::is_file_path;
use super::headers::POLICY;

#[test]
fn the_policy_is_same_origin_with_no_inline_code() {
    assert!(POLICY.contains("connect-src 'self';"));
    assert!(POLICY.contains("script-src 'self' 'wasm-unsafe-eval';"));
    assert!(!POLICY.contains("unsafe-inline"));
}

#[tokio::test]
async fn the_serve_layer_preserves_the_form_policy_and_defaults_other_pages_to_no_referrer() {
    use axum::{Router, body::Body, http::Request, http::header::REFERRER_POLICY};
    use axum::{middleware::from_fn_with_state, routing::get};
    use tower::ServiceExt;

    let app = Router::new()
        .route(
            "/form",
            get(|| async { ([(REFERRER_POLICY, "same-origin")], "") }),
        )
        .route("/other", get(|| async { "" }))
        .layer(from_fn_with_state(
            super::headers::policy(None),
            super::headers::security_headers,
        ));
    for (path, expected) in [("/form", "same-origin"), ("/other", "no-referrer")] {
        let req = Request::get(path).body(Body::empty()).unwrap();
        let response = app.clone().oneshot(req).await.unwrap();
        assert_eq!(response.headers()[REFERRER_POLICY], expected);
    }
}

#[test]
fn only_a_known_extension_names_a_file() {
    assert!(is_file_path("assets/app.css"));
    assert!(is_file_path("fgbudget_bg.wasm"));
    assert!(!is_file_path("budgets/2026.11"));
    assert!(!is_file_path("accounts/checking"));
}

mod delivery {
    use std::collections::HashMap;
    use std::io::Read;

    use axum::body::Bytes;
    use axum::http::header::{
        ACCEPT_ENCODING, CACHE_CONTROL, CONTENT_ENCODING, CONTENT_TYPE, ETAG, IF_NONE_MATCH, VARY,
    };
    use axum::http::{HeaderMap, HeaderValue, StatusCode};

    use crate::assets::bundle::{Encoded, Sizes, files};
    use crate::assets::encoding::{Encoding, accepted, encode};
    use crate::assets::file::{Sent, content_tag, file_response, is_compressible};

    fn asking(name: &'static str, value: &'static str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if !value.is_empty() {
            headers.insert(
                axum::http::HeaderName::from_static(name),
                HeaderValue::from_static(value),
            );
        }
        headers
    }

    fn page() -> Vec<u8> {
        "<p>the same line of an invented page</p>\n"
            .repeat(200)
            .into_bytes()
    }

    #[test]
    fn assets_accept_encoding_names_what_a_client_reads_and_q0_refuses() {
        let reads = |value| accepted(&asking("accept-encoding", value));
        assert_eq!(reads("gzip, deflate, br"), (true, true));
        assert_eq!(reads("GZIP;q=0.5"), (false, true));
        assert_eq!(reads("br;q=0, gzip"), (false, true));
        assert_eq!(reads("br;q=0.0, gzip; q=0"), (false, false));
        assert_eq!(reads("*"), (false, false));
        assert_eq!(reads("identity"), (false, false));
        assert_eq!(reads(""), (false, false));
        assert_eq!(ACCEPT_ENCODING.as_str(), "accept-encoding");
    }

    #[test]
    fn assets_each_coding_round_trips_and_is_dropped_when_it_saves_nothing() {
        let plain = page();
        let gzip = encode(Encoding::Gzip, &plain).unwrap();
        let mut back = Vec::new();
        flate2::read::GzDecoder::new(gzip.as_slice())
            .read_to_end(&mut back)
            .unwrap();
        assert_eq!(back, plain);
        let brotli = encode(Encoding::Brotli, &plain).unwrap();
        let mut back = Vec::new();
        brotli::Decompressor::new(brotli.as_slice(), 4096)
            .read_to_end(&mut back)
            .unwrap();
        assert_eq!(back, plain);
        assert!(brotli.len() < plain.len() / 4 && gzip.len() < plain.len() / 4);
        // Two bytes cannot shrink.
        assert_eq!(encode(Encoding::Gzip, b"ok"), None);
        assert_eq!(encode(Encoding::Brotli, b"ok"), None);
    }

    #[test]
    fn assets_only_text_types_are_compressed() {
        for path in [
            "fgbudget_bg.wasm",
            "fgbudget.js",
            "assets/app.css",
            "index.html",
        ] {
            assert!(is_compressible(path), "{path}");
        }
        for path in [
            "assets/icon.png",
            "favicon.ico",
            "assets/font.woff2",
            "budget",
        ] {
            assert!(!is_compressible(path), "{path}");
        }
    }

    #[test]
    fn assets_a_file_is_sent_in_the_smallest_coding_the_request_reads() {
        let encoded = Encoded::of(&page());
        let chosen = |value| {
            encoded
                .choose(&asking("accept-encoding", value))
                .map(|(encoding, _)| encoding)
        };
        assert_eq!(chosen("gzip, br"), Some(Encoding::Brotli));
        assert_eq!(chosen("gzip"), Some(Encoding::Gzip));
        assert_eq!(chosen("br;q=0, gzip"), Some(Encoding::Gzip));
        assert_eq!(chosen(""), None);
        assert_eq!(
            Encoded::default().choose(&asking("accept-encoding", "br")),
            None
        );
    }

    #[test]
    fn assets_a_validator_answers_304_without_a_body_and_differs_per_coding() {
        let plain = page();
        let tag = content_tag(&plain);
        assert_eq!(tag.len(), 32);
        assert_ne!(tag, content_tag(b"another build"));
        let send = |request: &HeaderMap, encoding| {
            let sent = Sent {
                path: "index.html",
                body: Bytes::from(plain.clone()),
                tag: &tag,
                encoding,
                is_weak: false,
            };
            file_response(request, sent)
        };
        let first = send(&HeaderMap::new(), None);
        assert_eq!(first.status(), StatusCode::OK);
        assert_eq!(first.headers()[CACHE_CONTROL], "no-cache");
        assert_eq!(first.headers()[VARY], "accept-encoding");
        assert_eq!(first.headers()[CONTENT_TYPE], "text/html; charset=utf-8");
        assert!(!first.headers().contains_key(CONTENT_ENCODING));
        let etag = first.headers()[ETAG].clone();
        assert_eq!(etag.to_str().unwrap(), format!("\"{tag}\""));

        let mut again = HeaderMap::new();
        again.insert(IF_NONE_MATCH, etag.clone());
        let unchanged = send(&again, None);
        assert_eq!(unchanged.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(unchanged.headers()[ETAG], etag);
        assert!(!unchanged.headers().contains_key(CONTENT_TYPE));

        // The brotli form has its own validator, so the plain one does not match it.
        let coded = send(&again, Some(Encoding::Brotli));
        assert_eq!(coded.status(), StatusCode::OK);
        assert_eq!(coded.headers()[CONTENT_ENCODING], "br");
        assert_eq!(
            coded.headers()[ETAG].to_str().unwrap(),
            format!("\"{tag}-br\"")
        );
        let stale = asking("if-none-match", "\"0000\", W/\"1111\"");
        assert_eq!(send(&stale, None).status(), StatusCode::OK);
        assert_eq!(
            send(&asking("if-none-match", "*"), None).status(),
            StatusCode::NOT_MODIFIED
        );
    }

    // Passes on an empty bundle too: the analysis gates embed only `.gitkeep`.
    #[test]
    fn assets_bundle_sizes_add_up_and_never_exceed_the_plain_bytes() {
        let files = files();
        let encoded: HashMap<&str, Encoded> = files
            .iter()
            .filter(|(path, _)| is_compressible(path))
            .map(|(path, bytes)| (*path, Encoded::of(bytes)))
            .collect();
        let sizes = Sizes::of(&files, &encoded);
        println!(
            "web bundle: {} files, raw {} bytes, gzip {} bytes, brotli {} bytes",
            sizes.files, sizes.raw, sizes.gzip, sizes.brotli
        );
        assert_eq!(sizes.files, files.len());
        assert!(sizes.gzip <= sizes.raw && sizes.brotli <= sizes.raw);
    }
}
