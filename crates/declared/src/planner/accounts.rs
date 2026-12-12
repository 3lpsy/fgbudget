use fgbudget_changes::new_id;
use fgbudget_orm::declared_row::Kind;

use super::action::Action;
use super::record::{Declared, Outcome, applied, is_renamed};
use super::resolve::{Candidate, Found, Resolver};
use super::state::State;
use crate::Declaration;

/// Accounts: created in declared order. A name, a type or the budget side follows the
/// declaration only when the declaration changed it; a person's rename, close or reopen
/// stays, and so does an account's place.
pub(super) fn plan(
    declaration: &Declaration,
    state: &State,
    resolver: &mut Resolver<'_>,
    out: &mut Outcome,
) {
    let candidates: Vec<Candidate<'_>> = state
        .accounts
        .iter()
        .map(|account| Candidate {
            id: &account.id,
            name: &account.name,
        })
        .collect();
    let mut steps = Vec::new();
    for account in &declaration.accounts {
        let (key, name) = (account.key.clone(), account.name.clone());
        let (kind, off_budget) = (account.kind, account.off_budget);
        let declared = Declared {
            name: name.clone(),
            kind: Some(kind.as_str().to_owned()),
            off_budget: Some(off_budget),
            ..Declared::default()
        };
        let named = Some(name.as_str());
        match resolver.resolve(Kind::Account, &key, named, &candidates, false, out) {
            Found::Row(record) => {
                let id = record.row_id.clone();
                let row = state.accounts.iter().find(|row| row.id == id);
                if is_renamed(&record, &name) && row.is_some_and(|row| row.name != name) {
                    let (key, id) = (key.clone(), id.clone());
                    steps.push(Action::RenameAccount { key, id, name });
                }
                let applied_kind = record.applied_kind.as_deref();
                if applied_kind.is_some_and(|applied| applied != kind.as_str()) {
                    let (key, id) = (key.clone(), id.clone());
                    steps.push(Action::SetAccountKind { key, id, kind });
                }
                let is_moved = record
                    .applied_off_budget
                    .is_some_and(|was| was != off_budget);
                if is_moved && row.is_some_and(|row| row.offbudget != off_budget) {
                    steps.push(Action::SetAccountOffBudget {
                        key,
                        id,
                        off_budget,
                    });
                }
                out.records.push(applied(&record, declared));
            }
            Found::Absent => {
                let id = new_id();
                let record = resolver.record(Kind::Account, &key, &id);
                out.records.push(applied(&record, declared));
                steps.push(Action::CreateAccount {
                    key,
                    id,
                    name,
                    kind,
                    off_budget,
                });
            }
            Found::Removed => {}
        }
    }
    out.actions.append(&mut steps);
}
