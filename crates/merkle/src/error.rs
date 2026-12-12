#[derive(Debug, thiserror::Error)]
pub enum MerkleError {
    /// Not the trie's JSON form: an unknown key, a hash outside 32 signed bits, or bad JSON.
    #[error("merkle trie is not valid JSON of the expected shape")]
    Json(#[from] serde_json::Error),
    /// Two tries differ along a path too deep to name a time before year 10000.
    #[error("merkle key is out of the timestamp range")]
    KeyRange,
}
