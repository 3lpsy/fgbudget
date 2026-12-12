mod node;
mod stored;

pub use node::generate_node_id;
pub(crate) use stored::{ensure_clock, load_clock, on_node, trie_over};
