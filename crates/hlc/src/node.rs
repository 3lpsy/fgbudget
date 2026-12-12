use std::fmt;
use std::str::FromStr;

use crate::InvalidNodeId;

const LEN: usize = 16;

/// The 16 characters that name a peer in a timestamp. Case is kept: it is part of the string
/// peers hash and compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId([u8; LEN]);

impl NodeId {
    /// The node of `Timestamp::ZERO` and of the `since` a client derives from a trie diff.
    pub const ZERO: Self = Self([b'0'; LEN]);

    /// One to sixteen hex digits, left-padded with `0` as upstream pads when it prints.
    pub fn new(node: &str) -> Result<Self, InvalidNodeId> {
        let bytes = node.as_bytes();
        if bytes.is_empty() || bytes.len() > LEN || !bytes.iter().all(u8::is_ascii_hexdigit) {
            return Err(InvalidNodeId);
        }
        let mut padded = [b'0'; LEN];
        padded[LEN - bytes.len()..].copy_from_slice(bytes);
        Ok(Self(padded))
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|byte| write!(f, "{}", char::from(*byte)))
    }
}

impl FromStr for NodeId {
    type Err = InvalidNodeId;

    fn from_str(node: &str) -> Result<Self, Self::Err> {
        Self::new(node)
    }
}
