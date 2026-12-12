use std::collections::HashSet;

use super::{Account, AccountSet};

impl AccountSet {
    /// Joins the answer for a later date window onto this one. An account's balance comes from
    /// the later answer; a transaction seen in both keeps the later copy.
    pub(crate) fn merge(mut self, later: Self) -> Self {
        for error in later.errlist {
            if !self.errlist.contains(&error) {
                self.errlist.push(error);
            }
        }
        for message in later.errors {
            if !self.errors.contains(&message) {
                self.errors.push(message);
            }
        }
        for connection in later.connections {
            if !self.connections.contains(&connection) {
                self.connections.push(connection);
            }
        }
        for account in later.accounts {
            match self.accounts.iter_mut().find(|a| is_same(a, &account)) {
                Some(earlier) => merge_account(earlier, account),
                None => self.accounts.push(account),
            }
        }
        self
    }
}

// An account id is unique only within its connection (version 2) or organization (version 1).
fn is_same(a: &Account, b: &Account) -> bool {
    a.id == b.id && a.conn_id == b.conn_id && a.org == b.org
}

fn merge_account(earlier: &mut Account, later: Account) {
    let mut transactions = std::mem::take(&mut earlier.transactions);
    let replaced: HashSet<&str> = later.transactions.iter().map(|t| t.id.as_str()).collect();
    transactions.retain(|old| !replaced.contains(old.id.as_str()));
    transactions.extend(later.transactions.iter().cloned());
    *earlier = later;
    // The protocol's order; the sort is stable, so equal times keep window order.
    transactions.sort_by_key(|transaction| transaction.posted);
    earlier.transactions = transactions;
}
