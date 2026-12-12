use super::{Action, ActionField, Condition, ConditionField, ConditionOp, Match, RuleRecurring};
use serde::{Deserialize, Serialize};

/// A rule as its editor sends it, for a create or a replace.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleInput {
    pub r#match: Match,
    pub conditions: Vec<Condition>,
    pub actions: Vec<Action>,
}

impl RuleInput {
    /// Why the rule cannot be saved, in words for the form.
    pub fn problem(&self) -> Option<&'static str> {
        let links = self
            .actions
            .iter()
            .filter(|a| a.field == ActionField::LinkRecurring)
            .count();
        let dates = self
            .conditions
            .iter()
            .filter(|c| c.field == ConditionField::ScheduledDate)
            .count();
        if links > 1 {
            Some("Keep one Link to recurring item action per rule")
        } else if dates > 0 && links == 0 {
            Some("Add a Link to recurring item action to use Scheduled date")
        } else if self.conditions.len() == 1
            && self
                .conditions
                .iter()
                .any(|c| c.field == ConditionField::ScheduledDate && c.value == "any")
        {
            Some("Add a condition that identifies the transaction for Any date")
        } else if dates > 1 {
            Some("Choose one scheduled date condition")
        } else if self.conditions.is_empty() {
            Some("Add a condition")
        } else if self.actions.is_empty() {
            Some("Add an action")
        } else if self
            .conditions
            .iter()
            .any(|condition| condition.value.trim().is_empty())
        {
            Some("Every condition needs a value")
        } else if self.conditions.iter().any(|condition| {
            condition.op == ConditionOp::IsBetween
                && !condition
                    .value
                    .parse::<i64>()
                    .ok()
                    .zip(
                        condition
                            .value_to
                            .as_deref()
                            .and_then(|s| s.parse::<i64>().ok()),
                    )
                    .is_some_and(|(lower, upper)| lower <= upper)
        }) {
            Some("Enter a lower and upper amount in ascending order")
        } else if self.actions.iter().any(|action| {
            action.field != ActionField::LinkRecurring && action.value.trim().is_empty()
        }) {
            Some("Every action needs a value")
        } else if let Some(action) = self
            .actions
            .iter()
            .find(|a| a.field == ActionField::LinkRecurring)
        {
            match &action.recurring {
                Some(RuleRecurring::Existing { id }) if !id.trim().is_empty() => None,
                Some(RuleRecurring::Schedule { next_due, .. }) => next_due
                    .parse::<crate::Date>()
                    .is_err()
                    .then_some("Enter a date for the recurring item"),
                _ => Some("Choose a recurring item or create one"),
            }
        } else {
            None
        }
    }
}
