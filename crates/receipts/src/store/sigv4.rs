//! AWS Signature Version 4 for the few bodiless S3 requests this crate makes: the signature
//! goes in the Authorization header, never in the URL.

use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

use crate::store::Credentials;
use crate::store::key::encode;

/// SHA-256 of an empty body, which every request here has.
pub(crate) const EMPTY_PAYLOAD: &str =
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

/// What is signed. `path` and `query` are already encoded exactly as they go on the wire.
pub(crate) struct Signable<'a> {
    pub(crate) method: &'a str,
    pub(crate) host: &'a str,
    pub(crate) path: &'a str,
    pub(crate) query: &'a str,
    /// `YYYYMMDDTHHMMSSZ`, also sent as `x-amz-date`.
    pub(crate) amz_date: &'a str,
    /// Further headers to sign, names in lower case.
    pub(crate) extra: &'a [(&'a str, &'a str)],
}

/// Query pairs encoded and sorted, as both the signature and the URL need them.
pub(crate) fn canonical_query(pairs: &[(&str, &str)]) -> String {
    let mut encoded: Vec<String> = pairs
        .iter()
        .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
        .collect();
    encoded.sort();
    encoded.join("&")
}

/// The Authorization header value, or `None` when the date is not in the expected form.
pub(crate) fn authorization(
    credentials: &Credentials,
    region: &str,
    request: &Signable<'_>,
) -> Option<String> {
    let date = request.amz_date.get(..8)?;
    let mut headers = vec![
        ("host", request.host),
        ("x-amz-content-sha256", EMPTY_PAYLOAD),
        ("x-amz-date", request.amz_date),
    ];
    headers.extend_from_slice(request.extra);
    headers.sort();
    let canonical_headers: String = headers
        .iter()
        .map(|(name, value)| format!("{name}:{}\n", value.trim()))
        .collect();
    let signed_headers = headers
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(";");
    let canonical_request = format!(
        "{}\n{}\n{}\n{canonical_headers}\n{signed_headers}\n{EMPTY_PAYLOAD}",
        request.method, request.path, request.query,
    );
    let scope = format!("{date}/{region}/s3/aws4_request");
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{}\n{scope}\n{}",
        request.amz_date,
        hex(&Sha256::digest(canonical_request.as_bytes())),
    );
    let secret = format!("AWS4{}", credentials.expose_secret());
    let mut key = mac(secret.as_bytes(), date.as_bytes())?;
    for part in [region, "s3", "aws4_request"] {
        key = mac(&key, part.as_bytes())?;
    }
    let signature = hex(&mac(&key, string_to_sign.as_bytes())?);
    Some(format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
        credentials.access_key_id(),
    ))
}

fn mac(key: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).ok()?;
    mac.update(data);
    Some(mac.finalize().into_bytes().to_vec())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
