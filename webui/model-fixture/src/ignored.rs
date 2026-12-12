use crate::FixtureBackend;
use crate::state::{InboxRow, InboxRowKind, Outcome, State, TxRow};
use fgbudget_webui_model::{BackendError, IgnoredTransaction};

pub(super) struct Ignored {
    pub summary: IgnoredTransaction,
    rows: Vec<(usize, TxRow)>,
    questions: Vec<InboxRow>,
}

impl FixtureBackend {
    pub(super) fn change_ignored(
        &self,
        budget: &str,
        change: impl FnOnce(&mut State) -> Outcome,
    ) -> Outcome {
        self.ensure_signed_in()?;
        self.ensure_writer()?;
        let mut books = self.books.borrow_mut();
        let book = books
            .get_mut(self.open.get())
            .filter(|b| b.budget.id == budget)
            .ok_or(BackendError::NotFound)?;
        change(&mut book.state)
    }
}

impl State {
    pub(super) fn ignore(&mut self, id: &str) -> Outcome {
        if self.ignored.iter().any(|group| group.summary.id == id) {
            return Ok(());
        }
        let row = self
            .transactions
            .iter()
            .find(|row| row.id == id)
            .ok_or(BackendError::NotFound)?;
        let peer = row.peer_id.as_deref();
        let belongs = |key: &str| key == id || Some(key) == peer;
        let rows: Vec<_> = self
            .transactions
            .iter()
            .enumerate()
            .filter(|(_, row)| belongs(&row.id))
            .map(|(i, row)| (i, row.clone()))
            .collect();
        if rows.iter().any(|(_, row)| row.reconciled) || peer.is_some() && rows.len() != 2 {
            return Err(BackendError::Conflict(
                "A reconciled or incomplete group cannot be ignored.".into(),
            ));
        }
        let shown = self.transaction(row);
        let member_count = rows
            .iter()
            .map(|(_, row)| 1 + row.splits.len() as u32)
            .sum();
        let summary = IgnoredTransaction {
            id: id.into(),
            date: shown.date.to_string(),
            account_name: shown.account_name,
            payee_name: shown.payee_name,
            amount: shown.amount,
            ignored_at: crate::seed::clock().now,
            member_count,
        };
        let involves_member = |item: &InboxRow| {
            belongs(&item.transaction_id)
                || matches!(&item.kind, InboxRowKind::Duplicate { other_id, .. } if belongs(other_id))
        };
        let (questions, open) = std::mem::take(&mut self.inbox)
            .into_iter()
            .partition(involves_member);
        self.inbox = open;
        let peer = peer.map(str::to_owned);
        self.transactions
            .retain(|row| row.id != id && Some(&row.id) != peer.as_ref());
        self.ignored.push(Ignored {
            summary,
            rows,
            questions,
        });
        Ok(())
    }
    pub(super) fn restore(&mut self, id: &str) -> Outcome {
        let at = self.ignored.iter().position(|group| group.summary.id == id);
        let Some(at) = at else {
            return self
                .transaction_by_id(id)
                .map(|_| ())
                .ok_or(BackendError::NotFound);
        };
        let group = self.ignored.remove(at);
        for (index, row) in group.rows {
            self.transactions
                .insert(index.min(self.transactions.len()), row);
        }
        for item in group.questions {
            if self.transaction_by_id(&item.transaction_id).is_some() {
                self.inbox.push(item);
            }
        }
        Ok(())
    }
}
