//! Rules: validated as a server would, listed with their sentences.
use async_trait::async_trait;

use crate::backend::FixtureBackend;
use crate::state::{Outcome, RuleRow, State};
use fgbudget_webui_model::{
    Action, ActionField, BackendError, Condition, ConditionField, ConditionOp, InboxMovedRule,
    InboxRules, Match, Rule, RuleApi, RuleInput,
};

impl State {
    fn ensure_rule(&self, input: &RuleInput) -> Outcome {
        if let Some(problem) = input.problem() {
            return Err(BackendError::invalid(problem));
        }
        for condition in &input.conditions {
            let is_known = match condition.field {
                ConditionField::Payee if condition.op.is_text_match() => true,
                ConditionField::Payee => self.payee_name(&condition.value).is_some(),
                ConditionField::Account => self.account_name(&condition.value).is_some(),
                ConditionField::ScheduledDate => matches!(condition.value.as_str(), "near" | "any"),
                ConditionField::Amount => condition.value.parse::<i64>().is_ok(),
                ConditionField::ImportedPayee | ConditionField::Notes => true,
            };
            if !is_known || !condition.field.ops().contains(&condition.op) {
                return Err(BackendError::invalid("A condition does not make sense"));
            }
        }
        for action in &input.actions {
            let is_known = match action.field {
                ActionField::TransferAccount => self
                    .accounts
                    .iter()
                    .any(|a| a.id == action.value && !a.closed),
                ActionField::LinkRecurring => match &action.recurring {
                    Some(fgbudget_webui_model::RuleRecurring::Existing { id }) => {
                        self.recurring.iter().any(|r| &r.id == id)
                    }
                    Some(fgbudget_webui_model::RuleRecurring::Schedule { .. }) => true,
                    None => false,
                },
                ActionField::Category => self.category_name(&action.value).is_some(),
                ActionField::Payee => self.payee_name(&action.value).is_some(),
                ActionField::Cleared => ["true", "false"].contains(&action.value.as_str()),
                ActionField::Notes => true,
            };
            if !is_known {
                return Err(BackendError::invalid("An action does not make sense"));
            }
        }
        Ok(())
    }

    /// What "always" does for a payee, as the server does: nothing when a rule already files it
    /// so, the rules that file it elsewhere moved, and otherwise a new rule.
    pub(super) fn always_rule(&mut self, payee: &str, category_id: &str) -> InboxRules {
        let is_payees = |rule: &RuleInput| {
            matches!(rule.conditions.as_slice(), [only] if only.field == ConditionField::Payee
                && only.op == ConditionOp::Is && only.value == payee)
        };
        let found: Vec<(usize, String)> = self
            .rules
            .iter()
            .enumerate()
            .filter(|(_, row)| is_payees(&row.rule))
            .filter_map(|(index, row)| {
                let mut actions = row.rule.actions.iter();
                let category = actions.find(|action| action.field == ActionField::Category)?;
                Some((index, category.value.clone()))
            })
            .collect();
        let mut done = InboxRules::default();
        if found.iter().any(|(_, set)| set == category_id) {
            return done;
        }
        for (index, before) in found.iter().cloned() {
            let row = &mut self.rules[index];
            for action in &mut row.rule.actions {
                if action.field == ActionField::Category {
                    category_id.clone_into(&mut action.value);
                }
            }
            let id = row.id.clone();
            done.moved.push(InboxMovedRule {
                id,
                category_id: before,
            });
        }
        if found.is_empty() {
            let id = self.new_id("rule");
            let condition = Condition {
                value_to: None,
                field: ConditionField::Payee,
                op: ConditionOp::Is,
                value: payee.to_owned(),
            };
            let action = Action {
                recurring: None,
                field: ActionField::Category,
                value: category_id.to_owned(),
            };
            let rule = RuleInput {
                r#match: Match::All,
                conditions: vec![condition],
                actions: vec![action],
            };
            self.rules.push(RuleRow {
                owner: None,
                id: id.clone(),
                rule,
            });
            done.made.push(id);
        }
        done
    }

    pub fn rule_views(&self) -> Vec<Rule> {
        let mut rules: Vec<_> = self
            .rules
            .iter()
            .map(|row| self.rule(row))
            .chain(
                self.recurring
                    .iter()
                    .filter(|r| {
                        !self
                            .rules
                            .iter()
                            .any(|rule| rule.owner.as_ref() == Some(&r.id))
                    })
                    .map(|row| self.schedule_rule(row)),
            )
            .collect();
        rules.sort_by(|a, b| a.id.cmp(&b.id));
        rules
    }

    pub fn create_rule(&mut self, input: RuleInput) -> Outcome<Rule> {
        self.ensure_rule(&input)?;
        let owner = self.apply_rule_schedule(None, &input)?;
        let row = RuleRow {
            owner,
            id: self.new_id("rule"),
            rule: input,
        };
        let view = self.rule(&row);
        self.rules.push(row);
        Ok(view)
    }

    pub fn update_rule(&mut self, id: &str, input: RuleInput) -> Outcome {
        self.ensure_rule(&input)?;
        let existing = self
            .rule_views()
            .into_iter()
            .find(|r| r.id == id)
            .ok_or(BackendError::NotFound)?;
        if !existing.editable {
            return Err(BackendError::invalid("Edit this rule in Actual"));
        }
        let owner = self.apply_rule_schedule(existing.recurring_id.as_deref(), &input)?;
        let row = RuleRow {
            id: id.to_owned(),
            rule: input,
            owner,
        };
        if let Some(index) = self.rules.iter().position(|r| r.id == id) {
            self.rules[index] = row;
        } else {
            self.rules.push(row);
        }
        Ok(())
    }

    pub fn delete_rule(&mut self, id: &str) -> Outcome {
        if self
            .rule_views()
            .iter()
            .any(|r| r.id == id && r.recurring_id.is_some())
        {
            return Err(BackendError::invalid("Delete this item from Recurring"));
        }
        let before = self.rules.len();
        self.rules.retain(|rule| rule.id != id);
        if self.rules.len() == before {
            Err(BackendError::NotFound)
        } else {
            Ok(())
        }
    }
}

#[async_trait(?Send)]
impl RuleApi for FixtureBackend {
    async fn rules(&self) -> Outcome<Vec<Rule>> {
        self.read(|state| Ok(state.rule_views()))
    }

    async fn create_rule(&self, input: RuleInput) -> Outcome<Rule> {
        self.write(|state| {
            if !self.has_features
                && input
                    .actions
                    .iter()
                    .any(|a| a.field == ActionField::LinkRecurring)
            {
                return Err(BackendError::FeatureDisabled);
            }
            state.create_rule(input)
        })
    }

    async fn update_rule(&self, id: &str, input: RuleInput) -> Outcome {
        self.write(|state| {
            if !self.has_features
                && (input
                    .actions
                    .iter()
                    .any(|a| a.field == ActionField::LinkRecurring)
                    || state.rule_views().iter().any(|r| {
                        r.id == id
                            && r.actions
                                .iter()
                                .any(|a| a.field == ActionField::LinkRecurring)
                    }))
            {
                return Err(BackendError::FeatureDisabled);
            }
            state.update_rule(id, input)
        })
    }

    async fn delete_rule(&self, id: &str) -> Outcome {
        self.write(|state| state.delete_rule(id))
    }
}
