use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use percent_encoding::percent_decode_str;

pub const BUCKET: &str = "receipts-inbound";
pub const REGION: &str = "garage";
pub const KEY_ID: &str = "GK0123456789abcdef01234567";
pub const SECRET: &str = "invented-secret-0123456789abcdef";

#[derive(Default)]
struct Bucket {
    objects: BTreeMap<String, Vec<u8>>,
    is_failing: bool,
    /// Every read of an object answers 503 while the listing works.
    is_failing_gets: bool,
    /// Keys whose read answers 500.
    failing_keys: BTreeSet<String>,
}

type Shared = Arc<Mutex<Bucket>>;

/// An S3-compatible bucket on loopback: list, get, copy and delete, path-style. It requires
/// a signature header and does not verify it; the store's own tests do.
pub struct FakeS3 {
    address: SocketAddr,
    shared: Shared,
}

fn decode(text: &str) -> String {
    percent_decode_str(text).decode_utf8().unwrap().into_owned()
}

fn list(bucket: &Bucket, query: &str) -> String {
    let pairs: BTreeMap<String, String> = url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect();
    let prefix = pairs.get("prefix").cloned().unwrap_or_default();
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">",
    );
    for (key, bytes) in bucket
        .objects
        .iter()
        .filter(|(key, _)| key.starts_with(&prefix))
    {
        xml += &format!(
            "<Contents><Key>{key}</Key><Size>{}</Size></Contents>",
            bytes.len()
        );
    }
    xml + "<IsTruncated>false</IsTruncated></ListBucketResult>"
}

async fn handle(
    State(shared): State<Shared>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> (StatusCode, Vec<u8>) {
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    };
    if !header("authorization").starts_with("AWS4-HMAC-SHA256") {
        return (StatusCode::FORBIDDEN, b"<Error/>".to_vec());
    }
    let mut bucket = shared.lock().unwrap();
    if bucket.is_failing {
        return (StatusCode::SERVICE_UNAVAILABLE, Vec::new());
    }
    let path = decode(uri.path());
    let Some(rest) = path.strip_prefix(&format!("/{BUCKET}")) else {
        return (StatusCode::NOT_FOUND, Vec::new());
    };
    match (
        method.as_str(),
        rest.strip_prefix('/').filter(|key| !key.is_empty()),
    ) {
        ("GET", None) => (
            StatusCode::OK,
            list(&bucket, uri.query().unwrap_or_default()).into_bytes(),
        ),
        ("GET", Some(_)) if bucket.is_failing_gets => (StatusCode::SERVICE_UNAVAILABLE, Vec::new()),
        ("GET", Some(key)) if bucket.failing_keys.contains(key) => {
            (StatusCode::INTERNAL_SERVER_ERROR, Vec::new())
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
            let source = decode(header("x-amz-copy-source"));
            let Some(bytes) = source
                .strip_prefix(&format!("/{BUCKET}/"))
                .and_then(|source| bucket.objects.get(source).cloned())
            else {
                return (StatusCode::NOT_FOUND, b"<Error/>".to_vec());
            };
            bucket.objects.insert(key.to_owned(), bytes);
            let xml = "<CopyObjectResult><ETag>\"invented\"</ETag></CopyObjectResult>";
            (StatusCode::OK, xml.as_bytes().to_vec())
        }
        _ => (StatusCode::METHOD_NOT_ALLOWED, Vec::new()),
    }
}

impl FakeS3 {
    pub async fn start() -> Self {
        let shared = Shared::default();
        let app = Router::new().fallback(handle).with_state(shared.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await });
        Self { address, shared }
    }

    pub fn endpoint(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn put(&self, key: &str, bytes: Vec<u8>) {
        self.shared
            .lock()
            .unwrap()
            .objects
            .insert(key.to_owned(), bytes);
    }

    /// Every key the bucket holds, sorted.
    pub fn keys(&self) -> Vec<String> {
        self.shared
            .lock()
            .unwrap()
            .objects
            .keys()
            .cloned()
            .collect()
    }

    /// Makes every request answer 503, or work again.
    pub fn fail(&self, is_failing: bool) {
        self.shared.lock().unwrap().is_failing = is_failing;
    }

    /// Makes every read of an object answer 503 while the listing works, or work again.
    pub fn fail_gets(&self, is_failing: bool) {
        self.shared.lock().unwrap().is_failing_gets = is_failing;
    }

    /// Makes reading this one key answer 500.
    pub fn fail_key(&self, key: &str) {
        self.shared
            .lock()
            .unwrap()
            .failing_keys
            .insert(key.to_owned());
    }
}
