use crate::Trie;

impl Trie {
    /// Keeps the two children with the greatest digits under every node, as both peers do
    /// after each batch. A node whose hash is zero or absent is left whole, as upstream leaves it.
    pub fn prune(&mut self) {
        if self.hash().unwrap_or(0) == 0 {
            return;
        }
        if (0..3).all(|digit| self.child(digit).is_some()) {
            *self.child_slot(0) = None;
        }
        for digit in 0..3 {
            if let Some(child) = self.child_slot(digit) {
                child.prune();
            }
        }
    }
}
