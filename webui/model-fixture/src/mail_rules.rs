//! The mail rules a budget keeps, in order, and the test of a drafted rule.
use crate::mail_conditions::{ensure_conditions, is_met};
use crate::mail_rows::{MailRuleRow, stamp};
use crate::seed::clock;
use crate::state::{Outcome, State, clean_name};
use fgbudget_webui_model::{
    BackendError, MAX_MAIL_RULES, MailActions, MailRule, MailRuleInput, MailRulePatch,
    MailRuleTest, MailRuleTestResult,
};

impl State {
    /// An ignore rule names nothing else; any other's ids must be the budget's.
    fn ensure_actions(&self, actions: &MailActions) -> Outcome {
        let names = [&actions.payee_id, &actions.category_id, &actions.account_id];
        if actions.ignore && names.iter().any(|id| id.is_some()) {
            return Err(BackendError::invalid(
                "A rule that ignores sets nothing else",
            ));
        }
        if let Some(payee) = &actions.payee_id
            && self.payee_name(payee).is_none()
        {
            return Err(BackendError::invalid("No such payee"));
        }
        if let Some(category) = &actions.category_id {
            self.ensure_category(category)?;
        }
        if let Some(account) = &actions.account_id {
            self.ensure_account(account)?;
        }
        Ok(())
    }

    fn mail_rule(&self, id: &str) -> Outcome<MailRule> {
        let rules = self.mail_rules();
        rules
            .into_iter()
            .find(|rule| rule.id == id)
            .ok_or(BackendError::NotFound)
    }

    pub fn create_mail_rule(&mut self, input: MailRuleInput) -> Outcome<MailRule> {
        if self.mail.rules.len() >= MAX_MAIL_RULES {
            return Err(BackendError::Conflict(
                "A budget keeps at most 200 mail rules".to_owned(),
            ));
        }
        let name = clean_name(&input.name)?;
        ensure_conditions(&input.conditions)?;
        self.ensure_actions(&input.actions)?;
        let id = self.new_id("mrule");
        let at = stamp(clock().now);
        let row = MailRuleRow {
            id: id.clone(),
            name,
            conditions: input.conditions,
            actions: input.actions,
            created_at: at.clone(),
            updated_at: at,
        };
        let last = self.mail.rules.len();
        let place = input
            .position
            .map_or(last, |at| usize::try_from(at).unwrap_or(last));
        self.mail.rules.insert(place.min(last), row);
        self.mail_rule(&id)
    }

    pub fn update_mail_rule(&mut self, id: &str, patch: MailRulePatch) -> Outcome<MailRule> {
        let name = patch.name.as_deref().map(clean_name).transpose()?;
        if let Some(conditions) = &patch.conditions {
            ensure_conditions(conditions)?;
        }
        if let Some(actions) = &patch.actions {
            self.ensure_actions(actions)?;
        }
        let row = self.mail.rules.iter_mut().find(|row| row.id == id);
        let row = row.ok_or(BackendError::NotFound)?;
        if let Some(name) = name {
            row.name = name;
        }
        if let Some(conditions) = patch.conditions {
            row.conditions = conditions;
        }
        if let Some(actions) = patch.actions {
            row.actions = actions;
        }
        row.updated_at = stamp(clock().now);
        self.mail_rule(id)
    }

    /// The messages it took keep their state; only their link to the rule goes.
    pub fn delete_mail_rule(&mut self, id: &str) -> Outcome {
        let before = self.mail.rules.len();
        self.mail.rules.retain(|row| row.id != id);
        if self.mail.rules.len() == before {
            return Err(BackendError::NotFound);
        }
        for row in &mut self.mail.messages {
            if row.message.rule_id.as_deref() == Some(id) {
                row.message.rule_id = None;
            }
        }
        Ok(())
    }

    pub fn move_mail_rule(&mut self, id: &str, position: u32) -> Outcome {
        let from = self.mail.rules.iter().position(|row| row.id == id);
        let from = from.ok_or(BackendError::NotFound)?;
        let row = self.mail.rules.remove(from);
        let last = self.mail.rules.len();
        let to = usize::try_from(position).unwrap_or(last).min(last);
        self.mail.rules.insert(to, row);
        Ok(())
    }

    pub fn test_mail_rule(&self, test: &MailRuleTest) -> Outcome<MailRuleTestResult> {
        ensure_conditions(&test.conditions)?;
        let row = self
            .mail
            .message(&test.message_id)
            .ok_or(BackendError::NotFound)?;
        let conditions: Vec<bool> = test
            .conditions
            .iter()
            .map(|condition| is_met(condition, &row.message))
            .collect();
        Ok(MailRuleTestResult {
            is_match: conditions.iter().all(|held| *held),
            conditions,
        })
    }
}
