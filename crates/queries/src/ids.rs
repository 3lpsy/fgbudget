use sea_orm::DbErr;

use crate::QueryError;

/// A random UUID (version 4), the form of id upstream's clients know users by.
pub fn new_uuid() -> Result<String, QueryError> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|_| QueryError::Db(DbErr::Custom("no system randomness".to_owned())))?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex::encode(bytes);
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}
