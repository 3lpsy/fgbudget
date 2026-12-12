use std::{cmp::Reverse, collections::BinaryHeap};

use crate::{Document, Passage, Picked, Query, best, passages::MAX_PASSAGE_CHARS};

#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct Candidate {
    score: Reverse<u32>,
    rank: usize,
    document: usize,
    text: String,
}

pub(crate) struct Ranking {
    by_length: Vec<BinaryHeap<Candidate>>,
    budget: usize,
}

impl Ranking {
    pub(crate) fn new(budget: usize) -> Self {
        Self {
            by_length: (0..=MAX_PASSAGE_CHARS.min(budget))
                .map(|_| BinaryHeap::new())
                .collect(),
            budget,
        }
    }

    pub(crate) fn add_document(&mut self, index: usize, lines: &[Passage], query: &Query) {
        for (rank, text) in best(lines, query, self.budget).into_iter().enumerate() {
            let size = text.chars().count();
            let score = Reverse(query.score(text));
            let key = (score, rank, index);
            let heap = &mut self.by_length[size];
            // Once this many earlier passages of equal length exist, this one can never fit.
            if heap.len() == self.budget / size {
                let top = heap
                    .peek()
                    .expect("a fitting length can keep at least one passage");
                if key >= (top.score, top.rank, top.document) {
                    continue;
                }
                heap.pop();
            }
            heap.push(Candidate {
                score,
                rank,
                document: index,
                text: text.to_owned(),
            });
        }
    }

    pub(crate) fn finish(self, documents: &[Document]) -> Vec<Picked> {
        let mut candidates: Vec<_> = self.by_length.into_iter().flatten().collect();
        candidates.sort_unstable();
        let mut left = self.budget;
        let mut picked = Vec::new();
        for candidate in candidates {
            let size = candidate.text.chars().count();
            if size <= left {
                let doc = &documents[candidate.document];
                left -= size;
                picked.push(Picked {
                    document_id: doc.id.clone(),
                    title: doc.title.clone(),
                    text: candidate.text,
                });
                if left == 0 {
                    break;
                }
            }
        }
        picked
    }
}

#[cfg(test)]
mod tests;
