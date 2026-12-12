/// The bytes are not the expected message. Upstream answers a request it cannot decode with
/// a 500 `internal-error`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("sync message does not decode: {0}")]
pub struct DecodeError(#[from] prost::DecodeError);
