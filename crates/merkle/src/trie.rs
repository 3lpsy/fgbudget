use std::str::FromStr;

use fgbudget_hlc::Timestamp;
use serde::Serialize;

use crate::key::key_digits;
use crate::{MerkleError, timestamp_hash};

/// One node, and so a whole trie. Field order is the key order of upstream's JSON: the digit
/// children ascending, then `hash`. `Trie::default()` is `{}`, the form a server starts from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Trie {
    #[serde(rename = "0", skip_serializing_if = "Option::is_none")]
    zero: Option<Box<Trie>>,
    #[serde(rename = "1", skip_serializing_if = "Option::is_none")]
    one: Option<Box<Trie>>,
    #[serde(rename = "2", skip_serializing_if = "Option::is_none")]
    two: Option<Box<Trie>>,
    // Absent is not zero: upstream's diff compares hashes strictly, so `{}` and `{"hash":0}`
    // differ. Signed, because JavaScript's XOR yields a signed 32-bit integer.
    #[serde(skip_serializing_if = "Option::is_none")]
    hash: Option<i32>,
}

impl Trie {
    /// `{"hash":0}`, upstream's `emptyTrie()`. A client's first clock holds `{}`, not this.
    pub fn zeroed() -> Self {
        Self {
            hash: Some(0),
            ..Self::default()
        }
    }

    /// XORs the timestamp's hash into the root and every node on its path. Inserting the same
    /// timestamp twice cancels it, so insert only a message that was not stored before.
    pub fn insert(&mut self, timestamp: &Timestamp) {
        let hash = timestamp_hash(timestamp);
        let mut node = self;
        node.xor(hash);
        for digit in key_digits(timestamp.millis()) {
            node = node.child_slot(digit).get_or_insert_default();
            node.xor(hash);
        }
    }

    /// The exact text upstream's `JSON.stringify` gives, as stored and sent in `merkle`.
    pub fn to_json(&self) -> Result<String, MerkleError> {
        Ok(serde_json::to_string(self)?)
    }

    pub fn from_json(json: &str) -> Result<Self, MerkleError> {
        Ok(serde_json::from_str(json)?)
    }

    /// The XOR of every inserted hash. An absent hash reads as 0, as it does upstream.
    pub fn root_hash(&self) -> i32 {
        self.hash.unwrap_or(0)
    }

    pub(crate) fn hash(&self) -> Option<i32> {
        self.hash
    }

    pub(crate) fn set_hash(&mut self, hash: i32) {
        self.hash = Some(hash);
    }

    pub(crate) fn child(&self, digit: u8) -> Option<&Trie> {
        match digit {
            0 => self.zero.as_deref(),
            1 => self.one.as_deref(),
            _ => self.two.as_deref(),
        }
    }

    pub(crate) fn child_slot(&mut self, digit: u8) -> &mut Option<Box<Trie>> {
        match digit {
            0 => &mut self.zero,
            1 => &mut self.one,
            _ => &mut self.two,
        }
    }

    fn xor(&mut self, hash: u32) {
        let old = self.hash.unwrap_or(0);
        self.hash = Some(old ^ hash.cast_signed());
    }
}

impl FromStr for Trie {
    type Err = MerkleError;

    fn from_str(json: &str) -> Result<Self, Self::Err> {
        Self::from_json(json)
    }
}
