use crate::draft::{Draft, Flow};
use fgbudget_webui_model::{Date, TransactionInput};

impl Draft {
    pub fn payment(today: Date, credit_id: String) -> Self {
        Self {
            flow: Flow::Transfer,
            to_account_id: credit_id,
            ..Self::new(today, None)
        }
    }

    /// Native transfers store a boundary category on the leg on budget.
    pub fn payment_input(
        &self,
        accounts: &[fgbudget_webui_model::Account],
    ) -> Result<TransactionInput, &'static str> {
        let mut input = self.to_input(None)?;
        let open = |id: &str| {
            accounts
                .iter()
                .find(|account| account.id == id && !account.closed)
        };
        let source = open(&input.account_id).ok_or("Choose an open funding account")?;
        let credit = open(&self.to_account_id)
            .filter(|account| account.kind == fgbudget_webui_model::AccountKind::Credit)
            .ok_or("Choose an open credit account")?;
        if source.on_budget != credit.on_budget {
            input.category_id = Some(
                (!self.category_id.is_empty())
                    .then(|| self.category_id.clone())
                    .ok_or("Choose an on-budget category")?,
            );
            if credit.on_budget {
                input.account_id = credit.id.clone();
                input.transfer_account_id = Some(source.id.clone());
                input.amount = -input.amount;
            }
        }
        Ok(input)
    }
}
