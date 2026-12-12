use std::collections::HashMap;

use fgbudget_webui_model::Notice;

/// A notice and whose budget it is about, when that is worth saying.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shown {
    pub notice: Notice,
    pub budget: String,
}

/// What the list draws: one notice, or several about the same thing under one block.
#[derive(Debug, Clone, PartialEq, Eq)]
// A handful live at once; boxing the common variant would cost more than its size saves.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Entry {
    One(Shown),
    Many(Vec<Shown>),
}

impl Entry {
    /// Stable while the entry stays what it is, so its open state survives a reload.
    pub(crate) fn key(&self) -> String {
        match self {
            Self::One(shown) => format!("one-{}", shown.notice.id),
            Self::Many(all) => all.first().map_or_else(String::new, |shown| {
                format!("many-{}-{}", shown.notice.source, shown.notice.code)
            }),
        }
    }
}

/// Folds the notices that share a source and a code into one entry, at the place of the
/// newest of them. The order within an entry and between entries is the server's.
pub(crate) fn grouped(items: Vec<Shown>) -> Vec<Entry> {
    let mut places: HashMap<(String, String), usize> = HashMap::new();
    let mut folded: Vec<Vec<Shown>> = Vec::new();
    for shown in items {
        let key = (shown.notice.source.clone(), shown.notice.code.clone());
        match places.get(&key) {
            Some(&at) => folded[at].push(shown),
            None => {
                places.insert(key, folded.len());
                folded.push(vec![shown]);
            }
        }
    }
    folded
        .into_iter()
        .map(|mut all| match all.len() {
            1 => all
                .pop()
                .map_or_else(|| Entry::Many(Vec::new()), Entry::One),
            _ => Entry::Many(all),
        })
        .collect()
}
