use fgbudget_hlc::{NodeId, Timestamp};

use crate::key::key_to_millis;
use crate::{MerkleError, Trie};

impl Trie {
    /// `None` when the root hashes agree. Otherwise the time to sync from: the earliest minute
    /// under the lowest path on which both tries have a node and the hashes differ, printed
    /// with counter 0 and node 0 as a client sends it in `since`.
    pub fn diff(&self, other: &Trie) -> Result<Option<Timestamp>, MerkleError> {
        if self.hash() == other.hash() {
            return Ok(None);
        }
        let (mut ours, mut theirs) = (self, other);
        let mut key = Vec::new();
        while let Some((digit, next_ours, next_theirs)) = first_difference(ours, theirs) {
            key.push(digit);
            (ours, theirs) = (next_ours, next_theirs);
        }
        let millis = key_to_millis(&key)?;
        Timestamp::new(millis, 0, NodeId::ZERO)
            .map(Some)
            .map_err(|_| MerkleError::KeyRange)
    }
}

// Pruning is lossy, so the walk stops at the first digit either side lacks: what was under it
// is unknown. Digits both sides lack are skipped.
fn first_difference<'a>(ours: &'a Trie, theirs: &'a Trie) -> Option<(u8, &'a Trie, &'a Trie)> {
    for digit in 0..3 {
        match (ours.child(digit), theirs.child(digit)) {
            (None, None) => continue,
            (Some(a), Some(b)) if a.hash() != b.hash() => return Some((digit, a, b)),
            (Some(_), Some(_)) => continue,
            _ => return None,
        }
    }
    None
}
