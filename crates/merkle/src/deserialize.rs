use std::fmt;

use serde::de::{Deserialize, Deserializer, Error, MapAccess, Visitor};

use crate::Trie;

const FIELDS: &[&str] = &["0", "1", "2", "hash"];

// By hand because the derive would also read a JSON array as a node. Only an object with the
// keys upstream writes is a trie; a repeated key keeps its last value, as `JSON.parse` does.
impl<'de> Deserialize<'de> for Trie {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(NodeVisitor)
    }
}

struct NodeVisitor;

impl<'de> Visitor<'de> for NodeVisitor {
    type Value = Trie;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a merkle trie node")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Trie, A::Error> {
        let mut node = Trie::default();
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "0" => *node.child_slot(0) = Some(map.next_value()?),
                "1" => *node.child_slot(1) = Some(map.next_value()?),
                "2" => *node.child_slot(2) = Some(map.next_value()?),
                "hash" => node.set_hash(map.next_value()?),
                other => return Err(A::Error::unknown_field(other, FIELDS)),
            }
        }
        Ok(node)
    }
}
