use sha2::{Digest, Sha256};

/// A digest of everything a preview rests on. An approval computes it again: a different
/// one means the budget moved and the person has not seen what would change now.
#[derive(Default)]
pub struct Basis(Sha256);

impl Basis {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one fact. Each is framed by its length, so two facts never read as one.
    pub fn add(&mut self, fact: &str) {
        self.0.update((fact.len() as u64).to_be_bytes());
        self.0.update(fact.as_bytes());
    }

    /// Adds a fact that may be absent; absent and empty differ.
    pub fn add_some(&mut self, fact: Option<&str>) {
        match fact {
            Some(fact) => {
                self.0.update([1]);
                self.add(fact);
            }
            None => self.0.update([0]),
        }
    }

    pub fn finish(self) -> String {
        hex::encode(self.0.finalize())
    }
}
