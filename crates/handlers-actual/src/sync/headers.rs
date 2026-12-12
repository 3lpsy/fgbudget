use axum::http::HeaderMap;

pub(crate) const FILE_ID: &str = "x-actual-file-id";

/// How a request carried one header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sent<'a> {
    Absent,
    Once(&'a str),
    /// More than once, or with bytes that are not text: no single value to read.
    Unusable,
}

pub(crate) fn sent<'a>(headers: &'a HeaderMap, name: &str) -> Sent<'a> {
    let mut values = headers.get_all(name).iter();
    match (values.next(), values.next()) {
        (None, _) => Sent::Absent,
        (Some(value), None) => value.to_str().map_or(Sent::Unusable, Sent::Once),
        _ => Sent::Unusable,
    }
}

/// Whether the body is declared as this media type, parameters aside.
pub(crate) fn is_content_type(headers: &HeaderMap, expected: &str) -> bool {
    let Sent::Once(value) = sent(headers, "content-type") else {
        return false;
    };
    let essence = value.split(';').next().unwrap_or_default().trim();
    essence.eq_ignore_ascii_case(expected)
}
