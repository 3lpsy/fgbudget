use std::collections::{HashMap, HashSet};

use fgbudget_orm::declared_row::{Kind, Model};

use super::action::{Action, Row};
use super::held::{Held, Reason};
use super::record::Outcome;
use crate::Declaration;

/// A live row a key could stand for.
#[derive(Debug, Clone, Copy)]
pub(super) struct Candidate<'a> {
    pub id: &'a str,
    pub name: &'a str,
}

/// What a declared key has in the budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Found {
    /// Its live row, with the record of what was last applied to it.
    Row(Model),
    /// No row and no record: one may be made.
    Absent,
    /// A person deleted its row.
    Removed,
}

/// Finds the row of each declared key: the recorded one while it lives, and for a key
/// without a record a row of the same name that no declared key has.
pub(super) struct Resolver<'a> {
    file_id: &'a str,
    recorded: HashMap<(Kind, &'a str), &'a Model>,
    /// Rows a declared key already stands for; a name match never takes one of them.
    claimed: HashSet<(Kind, String)>,
}

impl<'a> Resolver<'a> {
    pub fn new(file_id: &'a str, rows: &'a [Model], declaration: &Declaration) -> Self {
        let mut declared: HashSet<(Kind, &str)> = HashSet::new();
        for account in &declaration.accounts {
            declared.insert((Kind::Account, account.key.as_str()));
        }
        for group in &declaration.category_groups {
            declared.insert((Kind::Group, group.key.as_str()));
            for category in &group.categories {
                declared.insert((Kind::Category, category.key.as_str()));
            }
        }
        // A key that left the declaration frees its row for a key that names it now.
        let kept = rows
            .iter()
            .filter(|row| declared.contains(&(row.kind, row.key.as_str())));
        let recorded: HashMap<(Kind, &str), &Model> = kept
            .map(|row| ((row.kind, row.key.as_str()), row))
            .collect();
        let live = recorded.values().filter(|row| !row.removed);
        let claimed = live.map(|row| (row.kind, row.row_id.clone())).collect();
        Self {
            file_id,
            recorded,
            claimed,
        }
    }

    /// A record for a row made in this run, with nothing applied yet.
    pub fn record(&self, kind: Kind, key: &str, row_id: &str) -> Model {
        Model::new(self.file_id, kind, key, row_id)
    }

    /// What the key has among `candidates`, which are in the order a name match prefers
    /// them. A recorded row that is gone was deleted by a person and is remembered so.
    /// Without a record a row called `name` is adopted, and `or_first` takes the first free
    /// candidate when no name matches: the one income group of a budget, whatever it is called.
    pub fn resolve(
        &mut self,
        kind: Kind,
        key: &str,
        name: Option<&str>,
        candidates: &[Candidate<'_>],
        or_first: bool,
        out: &mut Outcome,
    ) -> Found {
        if let Some(record) = self.recorded.get(&(kind, key)) {
            let is_live = candidates.iter().any(|row| row.id == record.row_id);
            if is_live && !record.removed {
                return Found::Row((*record).clone());
            }
            out.records.push(Model {
                removed: true,
                ..(*record).clone()
            });
            out.held.push(Held {
                kind,
                key: key.to_owned(),
                reason: Reason::Removed,
            });
            return Found::Removed;
        }
        let Some(name) = name else {
            return Found::Absent;
        };
        let wanted = name.to_uppercase();
        let mut free = candidates
            .iter()
            .filter(|candidate| !self.claimed.contains(&(kind, candidate.id.to_owned())));
        let by_name = free
            .clone()
            .find(|candidate| candidate.name.to_uppercase() == wanted);
        let Some(found) = by_name.or_else(|| free.next().filter(|_| or_first)) else {
            return Found::Absent;
        };
        self.claimed.insert((kind, found.id.to_owned()));
        out.actions.push(Action::Adopt {
            kind,
            key: key.to_owned(),
            row: Row {
                id: found.id.to_owned(),
                name: found.name.to_owned(),
            },
        });
        // The name it has is what stands applied: every declared value that differs follows.
        let mut record = self.record(kind, key, found.id);
        record.applied_name = Some(found.name.to_owned());
        Found::Row(record)
    }
}
