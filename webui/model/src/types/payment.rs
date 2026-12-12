use super::{Account, AccountKind, Transaction};

impl Transaction {
    pub fn is_credit_payment_suggestion(&self, accounts: &[Account]) -> bool {
        if !self.imported
            || self.reconciled
            || self.is_transfer()
            || self.is_split()
            || self.category_id.is_some()
            || self.amount == 0
        {
            return false;
        }
        let Some(own) = accounts
            .iter()
            .find(|account| account.id == self.account_id && !account.closed)
        else {
            return false;
        };
        if self.amount > 0 {
            own.kind == AccountKind::Credit
        } else {
            self.has_transfer_text
                && own.kind != AccountKind::Credit
                && accounts
                    .iter()
                    .any(|account| account.kind == AccountKind::Credit && !account.closed)
        }
    }

    /// Paying down a credit account is the same payment in both registers.
    pub fn is_credit_payment(&self, accounts: &[Account]) -> bool {
        let Some(peer) = self.transfer_account_id.as_ref() else {
            return false;
        };
        let receiving = if self.amount > 0 {
            &self.account_id
        } else {
            peer
        };
        accounts
            .iter()
            .any(|account| account.id == *receiving && account.kind == AccountKind::Credit)
    }
}
