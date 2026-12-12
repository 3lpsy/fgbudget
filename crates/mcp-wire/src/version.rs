/// The revision a request names in `params._meta`, stateless and without a handshake.
pub const MODERN: &str = "2026-07-28";

/// The revisions served through `initialize`, newest first.
pub const LEGACY: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

/// A legacy request that names no version in a header is this one, as the transport says.
pub const LEGACY_DEFAULT: &str = "2025-03-26";

/// Every revision this endpoint answers, newest first.
pub const SUPPORTED: [&str; 4] = [MODERN, LEGACY[0], LEGACY[1], LEGACY[2]];

/// Which rules a request is answered by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Era {
    Modern,
    /// A legacy request, with the revision its header named or the default.
    Legacy(&'static str),
}

/// The legacy revision of this name, as the server spells it.
pub fn legacy(version: &str) -> Option<&'static str> {
    LEGACY.into_iter().find(|known| *known == version)
}
