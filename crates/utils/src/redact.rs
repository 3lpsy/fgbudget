/// Words that mark a field as a credential. A field whose name holds one is never kept.
const DENIED: [&str; 8] = [
    "token",
    "secret",
    "password",
    "authorization",
    "cookie",
    "cookies",
    "key",
    "headers",
];
/// Denied wherever it appears: a SimpleFIN access URL carries its credentials in the URL.
const DENIED_ANYWHERE: &str = "access_url";

/// Whether a named value may not be logged or stored for people to read: one part of its
/// name, split at `_`, `.` and `-`, is a denied word. `key_id`, `key_prefix` and their like stay:
/// an id or a shown prefix names a credential without being one.
pub fn is_denied_field(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    if name.contains(DENIED_ANYWHERE) {
        return true;
    }
    if name.ends_with("_id") || name.ends_with("_prefix") {
        return false;
    }
    name.split(['_', '.', '-'])
        .any(|part| DENIED.contains(&part))
}
