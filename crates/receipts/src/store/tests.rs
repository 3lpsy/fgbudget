//! The store against a fake S3 on loopback that checks every signature. Keys and credentials
//! are invented.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use percent_encoding::percent_decode_str;

use crate::store::sigv4::{self, EMPTY_PAYLOAD, Signable};
use crate::store::{
    Credentials, Outcome, Store, StoreConfig, StoreConfigError, StoreError, StoreLimits,
};

const BUCKET: &str = "receipts-inbound";
const REGION: &str = "garage";
const KEY_ID: &str = "GK0123456789abcdef01234567";
const SECRET: &str = "invented-secret-0123456789abcdef";

#[derive(Default)]
struct Bucket {
    objects: BTreeMap<String, Vec<u8>>,
    /// `METHOD /decoded/path` of every signed request, in order.
    requests: Vec<String>,
}

type Shared = Arc<Mutex<Bucket>>;

fn credentials() -> Credentials {
    Credentials::new(KEY_ID, SECRET).unwrap()
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
}

/// Signs what arrived with the known secret; only a client that signed the same bytes matches.
fn is_signed(method: &Method, uri: &Uri, headers: &HeaderMap) -> bool {
    let copy_source = header(headers, "x-amz-copy-source");
    let extra: Vec<(&str, &str)> = if copy_source.is_empty() {
        Vec::new()
    } else {
        vec![("x-amz-copy-source", copy_source)]
    };
    let signable = Signable {
        method: method.as_str(),
        host: header(headers, "host"),
        path: uri.path(),
        query: uri.query().unwrap_or_default(),
        amz_date: header(headers, "x-amz-date"),
        extra: &extra,
    };
    let expected = sigv4::authorization(&credentials(), REGION, &signable);
    header(headers, "x-amz-content-sha256") == EMPTY_PAYLOAD
        && expected.as_deref() == Some(header(headers, "authorization"))
}

fn decode(text: &str) -> String {
    percent_decode_str(text).decode_utf8().unwrap().into_owned()
}

fn list(bucket: &Bucket, query: &str) -> String {
    let pairs: BTreeMap<String, String> = url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect();
    let prefix = pairs.get("prefix").cloned().unwrap_or_default();
    let max: usize = pairs["max-keys"].parse().unwrap();
    let token = pairs.get("continuation-token");
    let mut keys = bucket
        .objects
        .iter()
        .filter(|(key, _)| key.starts_with(&prefix) && token.is_none_or(|token| *key > token));
    let page: Vec<_> = keys.by_ref().take(max).collect();
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">",
    );
    for (key, bytes) in &page {
        xml += &format!(
            "<Contents><Key>{key}</Key><Size>{}</Size></Contents>",
            bytes.len()
        );
    }
    match page.last().filter(|_| keys.next().is_some()) {
        Some((last, _)) => {
            xml += &format!(
                "<IsTruncated>true</IsTruncated><NextContinuationToken>{last}</NextContinuationToken>"
            );
        }
        None => xml += "<IsTruncated>false</IsTruncated>",
    }
    xml + "</ListBucketResult>"
}

async fn handle(
    State(shared): State<Shared>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> (StatusCode, Vec<u8>) {
    if !is_signed(&method, &uri, &headers) {
        return (StatusCode::FORBIDDEN, b"<Error/>".to_vec());
    }
    let mut bucket = shared.lock().unwrap();
    let path = decode(uri.path());
    bucket.requests.push(format!("{method} {path}"));
    let Some(rest) = path.strip_prefix(&format!("/{BUCKET}")) else {
        return (StatusCode::NOT_FOUND, Vec::new());
    };
    match (method.as_str(), rest.strip_prefix('/')) {
        ("GET", None) => {
            let xml = list(&bucket, uri.query().unwrap_or_default());
            (StatusCode::OK, xml.into_bytes())
        }
        ("GET", Some(key)) => match bucket.objects.get(key) {
            Some(bytes) => (StatusCode::OK, bytes.clone()),
            None => (StatusCode::NOT_FOUND, b"<Error/>".to_vec()),
        },
        ("DELETE", Some(key)) => {
            bucket.objects.remove(key);
            (StatusCode::NO_CONTENT, Vec::new())
        }
        ("PUT", Some(key)) => {
            let source = decode(header(&headers, "x-amz-copy-source"));
            let source = source.strip_prefix(&format!("/{BUCKET}/")).unwrap();
            let bytes = bucket.objects[source].clone();
            bucket.objects.insert(key.to_owned(), bytes);
            let xml = "<CopyObjectResult><ETag>\"invented\"</ETag></CopyObjectResult>";
            (StatusCode::OK, xml.as_bytes().to_vec())
        }
        _ => (StatusCode::METHOD_NOT_ALLOWED, Vec::new()),
    }
}

/// A fake bucket holding `keys`, each with its own key as content.
async fn fake_s3(keys: &[&str]) -> (SocketAddr, Shared) {
    let shared = Shared::default();
    for key in keys {
        let mut bucket = shared.lock().unwrap();
        bucket
            .objects
            .insert((*key).to_owned(), key.as_bytes().to_vec());
    }
    let app = Router::new().fallback(handle).with_state(shared.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    (address, shared)
}

fn config(endpoint: Option<String>) -> StoreConfig {
    StoreConfig {
        region: REGION.to_owned(),
        bucket: BUCKET.to_owned(),
        prefix: "inbound/".to_owned(),
        endpoint,
        processed_prefix: None,
        rejected_prefix: None,
    }
}

fn store_with(address: SocketAddr, config: StoreConfig, limits: StoreLimits) -> Store {
    let config = StoreConfig {
        endpoint: Some(format!("http://{address}")),
        ..config
    };
    Store::new(reqwest::Client::new(), config, credentials(), limits).unwrap()
}

fn store(address: SocketAddr) -> Store {
    store_with(address, config(None), StoreLimits::default())
}

fn keys(shared: &Shared) -> Vec<String> {
    shared.lock().unwrap().objects.keys().cloned().collect()
}

#[test]
fn signatures_match_the_published_s3_examples() {
    let credentials = Credentials::new(
        "AKIAIOSFODNN7EXAMPLE",
        "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
    )
    .unwrap();
    let get = Signable {
        method: "GET",
        host: "examplebucket.s3.amazonaws.com",
        path: "/test.txt",
        query: "",
        amz_date: "20130524T000000Z",
        extra: &[("range", "bytes=0-9")],
    };
    assert_eq!(
        sigv4::authorization(&credentials, "us-east-1", &get).unwrap(),
        "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, \
         SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, \
         Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
    );
    let query = sigv4::canonical_query(&[("prefix", "J"), ("max-keys", "2")]);
    assert_eq!(query, "max-keys=2&prefix=J");
    let list = Signable {
        method: "GET",
        path: "/",
        query: &query,
        extra: &[],
        ..get
    };
    assert!(
        sigv4::authorization(&credentials, "us-east-1", &list)
            .unwrap()
            .ends_with(
                "Signature=34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7"
            )
    );
}

#[test]
fn a_query_is_encoded_strictly_and_sorted() {
    let query = sigv4::canonical_query(&[("prefix", "in bound/a+b"), ("list-type", "2")]);
    assert_eq!(query, "list-type=2&prefix=in%20bound%2Fa%2Bb");
}

#[tokio::test]
async fn a_listing_follows_pages_and_stays_inside_the_prefix() {
    let (address, shared) = fake_s3(&[
        "inbound/",
        "inbound/a",
        "inbound/b",
        "inbound/c",
        "inbound/d",
        "inbound/e",
        "other/z",
    ])
    .await;
    let limits = StoreLimits {
        page_size: 2,
        ..StoreLimits::default()
    };
    let listing = store_with(address, config(None), limits)
        .list()
        .await
        .unwrap();
    let listed: Vec<&str> = listing.objects.iter().map(|o| o.key.as_str()).collect();
    assert_eq!(
        listed,
        [
            "inbound/a",
            "inbound/b",
            "inbound/c",
            "inbound/d",
            "inbound/e"
        ]
    );
    assert_eq!(listing.objects[0].size, 9);
    // The folder marker is not a message.
    assert_eq!(listing.skipped, 1);
    assert!(!listing.is_truncated);
    assert_eq!(shared.lock().unwrap().requests.len(), 3);
}

#[tokio::test]
async fn a_listing_stops_at_the_page_bound() {
    let (address, shared) = fake_s3(&[
        "inbound/a",
        "inbound/b",
        "inbound/c",
        "inbound/d",
        "inbound/e",
    ])
    .await;
    let limits = StoreLimits {
        page_size: 2,
        max_pages: 2,
        ..StoreLimits::default()
    };
    let listing = store_with(address, config(None), limits)
        .list()
        .await
        .unwrap();
    assert_eq!(listing.objects.len(), 4);
    assert!(listing.is_truncated);
    assert_eq!(shared.lock().unwrap().requests.len(), 2);
}

#[tokio::test]
async fn an_object_is_read_whole_or_refused_by_size() {
    let (address, shared) = fake_s3(&["inbound/msg 7+a=b"]).await;
    let big = vec![b'x'; 2048];
    shared
        .lock()
        .unwrap()
        .objects
        .insert("inbound/big".to_owned(), big);
    let limits = StoreLimits {
        max_object_bytes: 1024,
        ..StoreLimits::default()
    };
    let store = store_with(address, config(None), limits);
    // A key with a space, a plus and an equals sign survives encoding and signing.
    assert_eq!(
        store.get("inbound/msg 7+a=b").await.unwrap(),
        b"inbound/msg 7+a=b"
    );
    assert_eq!(
        store.get("inbound/big").await,
        Err(StoreError::TooLarge(1024))
    );
    assert_eq!(
        store.get("inbound/missing").await,
        Err(StoreError::NotFound)
    );
}

#[tokio::test]
async fn a_key_outside_the_prefix_is_refused_before_any_request() {
    let (address, shared) = fake_s3(&["other/z"]).await;
    let store = store(address);
    for key in [
        "other/z",
        "inbound/",
        "inbound/../other/z",
        "inbound//a",
        "inbound/a\nb",
        "",
    ] {
        assert_eq!(store.get(key).await, Err(StoreError::Key), "{key:?}");
        assert_eq!(store.delete(key).await, Err(StoreError::Key), "{key:?}");
        let finished = store.finish(key, Outcome::Processed).await;
        assert_eq!(finished, Err(StoreError::Key), "{key:?}");
    }
    assert!(shared.lock().unwrap().requests.is_empty());
}

#[tokio::test]
async fn a_finished_message_is_deleted_or_moved_out_of_the_listing() {
    let (address, shared) = fake_s3(&["inbound/a", "inbound/b", "inbound/c"]).await;
    let moving = StoreConfig {
        processed_prefix: Some("processed/".to_owned()),
        ..config(None)
    };
    let store = store_with(address, moving, StoreLimits::default());
    store.finish("inbound/a", Outcome::Processed).await.unwrap();
    // No rejected prefix is configured, so a refused message is deleted.
    store.finish("inbound/b", Outcome::Rejected).await.unwrap();
    assert_eq!(keys(&shared), ["inbound/c", "processed/a"]);
    assert_eq!(shared.lock().unwrap().objects["processed/a"], b"inbound/a");
    let listing = store.list().await.unwrap();
    assert_eq!(listing.objects.len(), 1);
    store.delete("inbound/c").await.unwrap();
    assert_eq!(keys(&shared), ["processed/a"]);
}

#[tokio::test]
async fn a_wrong_secret_is_denied() {
    let (address, _) = fake_s3(&["inbound/a"]).await;
    let config = StoreConfig {
        endpoint: Some(format!("http://{address}")),
        ..config(None)
    };
    let wrong = Credentials::new(KEY_ID, "another-invented-secret").unwrap();
    let store = Store::new(
        reqwest::Client::new(),
        config,
        wrong,
        StoreLimits::default(),
    )
    .unwrap();
    assert_eq!(store.list().await, Err(StoreError::Denied));
    assert_eq!(store.get("inbound/a").await, Err(StoreError::Denied));
}

#[test]
fn settings_are_checked_before_any_request() {
    let new = |config: StoreConfig| {
        Store::new(
            reqwest::Client::new(),
            config,
            credentials(),
            StoreLimits::default(),
        )
        .map(|_| ())
    };
    assert_eq!(new(config(None)), Ok(()));
    assert_eq!(
        new(config(Some("https://s3.example.test".to_owned()))),
        Ok(())
    );
    assert_eq!(new(config(Some("http://[::1]:3900".to_owned()))), Ok(()));
    for endpoint in [
        "http://s3.example.test",
        "ftp://127.0.0.1",
        "https://user:pass@s3.example.test",
        "https://s3.example.test/path",
        "https://s3.example.test/?x=1",
        "not a url",
    ] {
        let refused = new(config(Some(endpoint.to_owned())));
        assert!(
            matches!(refused, Err(StoreConfigError::Endpoint(_))),
            "{endpoint}"
        );
    }
    let with = |change: fn(&mut StoreConfig)| {
        let mut config = config(None);
        change(&mut config);
        new(config)
    };
    assert_eq!(
        with(|c| c.bucket = "Has.Dots".to_owned()),
        Err(StoreConfigError::Bucket)
    );
    assert_eq!(
        with(|c| c.region = "us east".to_owned()),
        Err(StoreConfigError::Region)
    );
    assert!(matches!(
        with(|c| c.prefix = "inbound".to_owned()),
        Err(StoreConfigError::Prefix(_))
    ));
    // A destination under the inbound prefix would be listed and handled again.
    assert!(matches!(
        with(|c| c.processed_prefix = Some("inbound/done/".to_owned())),
        Err(StoreConfigError::Prefix(_))
    ));
    assert!(matches!(
        with(|c| {
            c.prefix = String::new();
            c.rejected_prefix = Some("rejected/".to_owned());
        }),
        Err(StoreConfigError::Prefix(_))
    ));
    let limits = StoreLimits {
        page_size: 0,
        ..StoreLimits::default()
    };
    let refused = Store::new(reqwest::Client::new(), config(None), credentials(), limits);
    assert!(matches!(refused, Err(StoreConfigError::Limit(_))));
}

#[test]
fn the_secret_comes_from_a_file_and_never_prints() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), format!("{SECRET}\n")).unwrap();
    let from_file = Credentials::from_file(KEY_ID, file.path()).unwrap();
    assert_eq!(from_file, credentials());
    assert_eq!(format!("{from_file:?}"), "Credentials(redacted)");

    std::fs::write(file.path(), "two words\n").unwrap();
    let refused = Credentials::from_file(KEY_ID, file.path());
    assert_eq!(refused, Err(StoreConfigError::SecretKey));
    let missing = Credentials::from_file(KEY_ID, &file.path().with_extension("missing"));
    assert_eq!(
        missing,
        Err(StoreConfigError::SecretFile(std::io::ErrorKind::NotFound))
    );
    assert_eq!(
        Credentials::new("short", SECRET),
        Err(StoreConfigError::AccessKeyId)
    );
}
