/// A row to rename. `domain` is what its name must be unique in, case aside: a category's
/// group, or nothing for groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Rename {
    pub key: String,
    pub id: String,
    pub from: String,
    pub to: String,
    pub domain: String,
}

/// The name a row holds between the two steps of a swap. Clients may show it for a moment.
fn aside(id: &str) -> String {
    format!("renaming {id}")
}

/// The renames as `(key, id, name)` steps in an order clients accept: a row takes a name
/// only once the row holding it has given it up. Rows that wait on each other, as two that
/// swap names do, are freed by one of them stepping aside to a temporary name first.
pub(super) fn order(renames: &[Rename]) -> Vec<(String, String, String)> {
    let mut held: Vec<String> = renames.iter().map(|r| r.from.to_uppercase()).collect();
    let mut pending: Vec<usize> = (0..renames.len()).collect();
    let mut steps = Vec::with_capacity(renames.len());
    while let Some(&first) = pending.first() {
        // Who, still waiting, holds the name `at` wants.
        let holder = |at: usize, held: &[String]| {
            let wanted = renames[at].to.to_uppercase();
            let blocks = |other: &usize| {
                *other != at
                    && renames[*other].domain == renames[at].domain
                    && held[*other] == wanted
            };
            pending.iter().copied().find(blocks)
        };
        let free = pending.iter().position(|at| holder(*at, &held).is_none());
        let (at, name) = match (free, holder(first, &held)) {
            (Some(place), _) => {
                let at = pending.remove(place);
                (at, renames[at].to.clone())
            }
            // Everyone waits: the first one's holder steps aside, which frees the first.
            (None, Some(holder)) => {
                let name = aside(&renames[holder].id);
                held[holder] = name.to_uppercase();
                (holder, name)
            }
            (None, None) => break,
        };
        let rename = &renames[at];
        steps.push((rename.key.clone(), rename.id.clone(), name));
    }
    steps
}
