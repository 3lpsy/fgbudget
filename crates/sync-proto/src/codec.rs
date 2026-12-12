use crate::DecodeError;

/// Decodes one of this crate's messages. Unknown fields are skipped, as every protobuf reader
/// does; the caller bounds the size of `bytes`.
pub fn decode<M: prost::Message + Default>(bytes: &[u8]) -> Result<M, DecodeError> {
    Ok(M::decode(bytes)?)
}

/// Fields in tag order with defaults left out, the bytes upstream's encoder gives.
pub fn encode<M: prost::Message>(message: &M) -> Vec<u8> {
    message.encode_to_vec()
}
