use url::{Host, Url};

use crate::store::key::encode_path;
use crate::store::{StoreConfig, StoreConfigError};

/// The bucket's address: AWS virtual-hosted, or path-style under an endpoint override.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) region: String,
    pub(crate) bucket: String,
    /// `scheme://host[:port]`, no trailing slash.
    origin: String,
    /// The Host header exactly as the HTTP client sends it; it is signed.
    pub(crate) host: String,
    /// `/bucket` when path-style, else empty.
    root: String,
}

impl Target {
    pub(crate) fn new(config: &StoreConfig) -> Result<Self, StoreConfigError> {
        let region = config.region.trim();
        let is_region_char = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        if !(1..=32).contains(&region.len()) || !region.chars().all(is_region_char) {
            return Err(StoreConfigError::Region);
        }
        // No dots: a dotted name does not match the wildcard certificate of a virtual host.
        let bucket = config.bucket.trim();
        let is_bucket = (3..=63).contains(&bucket.len())
            && bucket.chars().all(is_region_char)
            && !bucket.starts_with('-')
            && !bucket.ends_with('-');
        if !is_bucket {
            return Err(StoreConfigError::Bucket);
        }
        let (url, root) = match config.endpoint.as_deref().map(str::trim) {
            Some(endpoint) => (parse_endpoint(endpoint)?, format!("/{bucket}")),
            None => {
                let aws = format!("https://{bucket}.s3.{region}.amazonaws.com");
                let url = Url::parse(&aws).map_err(|_| StoreConfigError::Endpoint("not a URL"))?;
                (url, String::new())
            }
        };
        let name = url
            .host_str()
            .ok_or(StoreConfigError::Endpoint("no host"))?;
        let host = match url.port() {
            Some(port) => format!("{name}:{port}"),
            None => name.to_owned(),
        };
        Ok(Self {
            region: region.to_owned(),
            bucket: bucket.to_owned(),
            origin: format!("{}://{host}", url.scheme()),
            host,
            root,
        })
    }

    /// The signed path of the bucket itself, for a listing.
    pub(crate) fn bucket_path(&self) -> String {
        if self.root.is_empty() {
            "/".to_owned()
        } else {
            self.root.clone()
        }
    }

    pub(crate) fn object_path(&self, key: &str) -> String {
        format!("{}/{}", self.root, encode_path(key))
    }

    /// The `x-amz-copy-source` value of an object in this bucket.
    pub(crate) fn copy_source(&self, key: &str) -> String {
        format!("/{}/{}", self.bucket, encode_path(key))
    }

    pub(crate) fn url(&self, path: &str, query: &str) -> String {
        if query.is_empty() {
            format!("{}{path}", self.origin)
        } else {
            format!("{}{path}?{query}", self.origin)
        }
    }
}

// https, or plain http to a loopback address: a test's fake store or one on the same host.
fn parse_endpoint(endpoint: &str) -> Result<Url, StoreConfigError> {
    let url = Url::parse(endpoint).map_err(|_| StoreConfigError::Endpoint("not a URL"))?;
    let is_loopback = match url.host() {
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        _ => false,
    };
    match url.scheme() {
        "https" if url.host_str().is_some_and(|host| !host.is_empty()) => {}
        "http" if is_loopback => {}
        _ => {
            return Err(StoreConfigError::Endpoint(
                "must use https, or http to a loopback address",
            ));
        }
    }
    let has_credentials = !url.username().is_empty() || url.password().is_some();
    let has_path = !matches!(url.path(), "" | "/");
    if has_credentials || has_path || url.query().is_some() || url.fragment().is_some() {
        return Err(StoreConfigError::Endpoint(
            "must not carry credentials, a path, a query or a fragment",
        ));
    }
    Ok(url)
}
