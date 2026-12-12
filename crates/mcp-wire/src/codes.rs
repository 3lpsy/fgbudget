//! JSON-RPC error codes: the standard ones, and the MCP transport's.

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
pub const INTERNAL_ERROR: i64 = -32603;
/// The server refused the request before reading the message: its credential, origin, limit
/// or switch. `data.code` holds the house's code.
pub const REFUSED: i64 = -32001;
/// A required MCP header is missing or says something the body does not.
pub const HEADER_MISMATCH: i64 = -32020;
pub const UNSUPPORTED_VERSION: i64 = -32022;
