//! Payees: the list with its counts, and the writes.
use async_trait::async_trait;

use crate::backend::FixtureBackend;
use crate::state::{Outcome, PayeeRow, State, clean_name};
use fgbudget_webui_model::{
    ActionField, BackendError, ConditionField, MergePayeesInput, Payee, PayeeApi, PayeeInput,
};

impl State {
    pub fn payee_views(&self) -> Vec<Payee> {
        let mut payees: Vec<Payee> = self
            .payees
            .iter()
            .map(|row| {
                let used = || {
                    self.transactions
                        .iter()
                        .filter(|t| t.payee_id.as_deref() == Some(&row.id))
                };
                let rule_category = self
                    .rules
                    .iter()
                    .filter(|rule| {
                        rule.rule.conditions.iter().any(|c| {
                            c.field == ConditionField::Payee
                                && !c.op.is_text_match()
                                && c.value == row.id
                        })
                    })
                    .flat_map(|rule| &rule.rule.actions)
                    .find(|action| action.field == ActionField::Category)
                    .and_then(|action| self.category_name(&action.value));
                Payee {
                    id: row.id.clone(),
                    name: row.name.clone(),
                    transaction_count: u32::try_from(used().count()).unwrap_or(u32::MAX),
                    last_used: used().map(|transaction| transaction.date).max(),
                    rule_category_name: rule_category,
                }
            })
            .collect();
        payees.sort_by_key(|payee| payee.name.to_lowercase());
        payees
    }

    pub fn create_payee(&mut self, input: PayeeInput) -> Outcome<Payee> {
        let name = clean_name(&input.name)?;
        if self
            .payees
            .iter()
            .any(|payee| payee.name.eq_ignore_ascii_case(&name))
        {
            return Err(BackendError::Conflict(
                "A payee has that name already".into(),
            ));
        }
        let id = self.new_id("payee");
        self.payees.push(PayeeRow {
            id: id.clone(),
            name: name.clone(),
        });
        Ok(Payee {
            id,
            name,
            transaction_count: 0,
            last_used: None,
            rule_category_name: None,
        })
    }

    pub fn update_payee(&mut self, id: &str, input: PayeeInput) -> Outcome {
        let name = clean_name(&input.name)?;
        if self
            .payees
            .iter()
            .any(|payee| payee.id != id && payee.name.eq_ignore_ascii_case(&name))
        {
            return Err(BackendError::Conflict(
                "A payee has that name already".into(),
            ));
        }
        let row = self
            .payees
            .iter_mut()
            .find(|payee| payee.id == id)
            .ok_or(BackendError::NotFound)?;
        row.name = name;
        Ok(())
    }

    /// Its transactions stay, without a payee; rules that name it go with it.
    pub fn delete_payee(&mut self, id: &str) -> Outcome {
        if !self.payees.iter().any(|payee| payee.id == id) {
            return Err(BackendError::NotFound);
        }
        self.payees.retain(|payee| payee.id != id);
        for transaction in self
            .transactions
            .iter_mut()
            .filter(|t| t.payee_id.as_deref() == Some(id))
        {
            transaction.payee_id = None;
        }
        self.rules.retain(|rule| {
            !rule
                .rule
                .conditions
                .iter()
                .any(|c| c.field == ConditionField::Payee && !c.op.is_text_match() && c.value == id)
        });
        Ok(())
    }

    /// Every listed payee's transactions and rules go to `id`; the listed payees go away.
    pub fn merge_payees(&mut self, id: &str, merged: &[String]) -> Outcome {
        if !self.payees.iter().any(|payee| payee.id == id) {
            return Err(BackendError::NotFound);
        }
        let is_known = |other: &String| self.payees.iter().any(|payee| payee.id == *other);
        if merged.is_empty() || merged.iter().any(|other| other == id || !is_known(other)) {
            return Err(BackendError::invalid("Choose other payees to merge in"));
        }
        for transaction in &mut self.transactions {
            if transaction
                .payee_id
                .as_ref()
                .is_some_and(|payee| merged.contains(payee))
            {
                transaction.payee_id = Some(id.to_owned());
            }
        }
        for rule in &mut self.rules {
            let conditions = rule.rule.conditions.iter_mut();
            let named = conditions
                .filter(|c| c.field == ConditionField::Payee && !c.op.is_text_match())
                .map(|c| &mut c.value);
            let actions = rule.rule.actions.iter_mut();
            let set = actions
                .filter(|a| a.field == ActionField::Payee)
                .map(|a| &mut a.value);
            for value in named.chain(set).filter(|value| merged.contains(value)) {
                *value = id.to_owned();
            }
        }
        self.payees.retain(|payee| !merged.contains(&payee.id));
        Ok(())
    }
}

#[async_trait(?Send)]
impl PayeeApi for FixtureBackend {
    async fn payees(&self) -> Outcome<Vec<Payee>> {
        self.read(|state| Ok(state.payee_views()))
    }

    async fn create_payee(&self, input: PayeeInput) -> Outcome<Payee> {
        self.write(|state| state.create_payee(input))
    }

    async fn update_payee(&self, id: &str, input: PayeeInput) -> Outcome {
        self.write(|state| state.update_payee(id, input))
    }

    async fn delete_payee(&self, id: &str) -> Outcome {
        self.write(|state| state.delete_payee(id))
    }

    async fn merge_payees(&self, id: &str, input: MergePayeesInput) -> Outcome {
        self.write(|state| state.merge_payees(id, &input.payee_ids))
    }
}
