/// Why a store setting was refused before any request was made. No variant repeats a value.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreConfigError {
    #[error("the region must be 1 to 32 of a-z, 0-9 and `-`")]
    Region,
    #[error(
        "the bucket must be 3 to 63 of a-z, 0-9 and `-`, starting and ending with a letter or digit"
    )]
    Bucket,
    #[error("invalid prefix: {0}")]
    Prefix(&'static str),
    #[error("invalid endpoint: {0}")]
    Endpoint(&'static str),
    #[error("the access key id must be 16 to 128 letters and digits")]
    AccessKeyId,
    #[error("the secret key is empty, too long or holds characters a key cannot")]
    SecretKey,
    #[error("the secret key file could not be read: {0}")]
    SecretFile(std::io::ErrorKind),
    #[error("invalid limit: {0}")]
    Limit(&'static str),
}

/// Why a bucket request gave no usable answer. No variant carries a URL, a header or a body.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    #[error("the object key is outside the configured prefix or is not a plain key")]
    Key,
    #[error("the bucket refused the credentials or the action")]
    Denied,
    #[error("the object does not exist")]
    NotFound,
    #[error("the bucket answered {0}")]
    Status(u16),
    #[error("the bucket did not answer in time")]
    Timeout,
    #[error("the bucket could not be reached: {0}")]
    Transport(String),
    #[error("the answer was larger than {0} bytes")]
    TooLarge(usize),
    #[error("the bucket's answer was not usable: {0}")]
    Malformed(&'static str),
}
