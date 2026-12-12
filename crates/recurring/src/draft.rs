use chrono::NaiveDate;
use fgbudget_actual_schedules::{Amount, Terms, When, link_actions, next_date, to_repr};
use fgbudget_changes::{NewSchedule, RuleRow, new_id};
use fgbudget_recurring_detect::Cadence;

use crate::cadence::recurs_for;

/// A recurring item to create.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub name: Option<String>,
    pub payee: Option<String>,
    pub account: Option<String>,
    pub amount: Amount,
    pub cadence: Cadence,
    /// A day the cadence falls on: the first charge, or the last one seen.
    pub start: NaiveDate,
}

impl Draft {
    pub fn terms(&self) -> Terms {
        Terms {
            payee: self.payee.clone(),
            account: self.account.clone(),
            amount: Some(self.amount),
            when: Some(When::Recurs(recurs_for(self.cadence, self.start).config())),
            others: Vec::new(),
        }
    }

    /// The schedule and rule an Actual client would write, due next on or after `from`.
    pub fn plan(&self, from: NaiveDate) -> NewSchedule {
        let terms = self.terms();
        let id = new_id();
        let next = terms.when.as_ref().and_then(|when| next_date(when, from));
        NewSchedule {
            rule_id: new_id(),
            next_id: new_id(),
            name: self.name.clone(),
            rule: RuleRow {
                stage: None,
                conditions_op: "and".to_owned(),
                conditions: terms.write(),
                actions: link_actions(&id),
            },
            next_date: next.map(to_repr),
            id,
        }
    }
}
