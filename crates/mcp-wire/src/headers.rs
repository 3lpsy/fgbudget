use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// One request header as the transport read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Header<'a> {
    #[default]
    Absent,
    Once(&'a str),
    /// Sent twice, or not text.
    Unusable,
}

/// The MCP headers of a request.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sent<'a> {
    /// `MCP-Protocol-Version`.
    pub protocol_version: Header<'a>,
    /// `Mcp-Method`.
    pub method: Header<'a>,
    /// `Mcp-Name`, plain or `=?base64?...?=`.
    pub name: Header<'a>,
}

/// Whether `Mcp-Name` names this tool, in either of its spellings.
pub(crate) fn is_name(header: Header<'_>, name: &str) -> bool {
    let Header::Once(sent) = header else {
        return false;
    };
    let encoded = sent
        .strip_prefix("=?base64?")
        .and_then(|rest| rest.strip_suffix("?="));
    match encoded {
        Some(encoded) => STANDARD
            .decode(encoded)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .is_some_and(|decoded| decoded == name),
        None => sent == name,
    }
}
