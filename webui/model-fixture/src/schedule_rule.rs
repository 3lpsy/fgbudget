use crate::recurring_rows::RecurringRow;
use crate::recurring_writes::check_name;
use crate::seed::clock;
use crate::state::{Outcome, RuleRow, State};
use fgbudget_webui_model::{
    Action, ActionField, BackendError, Condition, ConditionField, ConditionOp, Match,
    RecurringCadence, RecurringStatus, Rule, RuleInput, RuleRecurring,
};

fn condition(field: ConditionField, value: String) -> Condition {
    Condition {
        field,
        op: ConditionOp::Is,
        value,
        value_to: None,
    }
}

impl State {
    pub(super) fn schedule_rule(&self, row: &RecurringRow) -> Rule {
        let mut conditions = Vec::new();
        if let Some(id) = &row.payee_id {
            conditions.push(condition(ConditionField::Payee, id.clone()));
        }
        if let Some(id) = &row.account_id {
            conditions.push(condition(ConditionField::Account, id.clone()));
        }
        if row.low != 0 || row.high != 0 {
            let mut amount = condition(ConditionField::Amount, row.low.to_string());
            if row.low != row.high {
                amount.op = ConditionOp::IsBetween;
                amount.value_to = Some(row.high.to_string());
            }
            conditions.push(amount);
        }
        conditions.push(condition(
            ConditionField::ScheduledDate,
            if row.any_date { "any" } else { "near" }.into(),
        ));
        let action = Action {
            field: ActionField::LinkRecurring,
            value: String::new(),
            recurring: Some(RuleRecurring::Schedule {
                name: row.name.clone(),
                cadence: row.cadence,
                next_due: row.next_due.map(|d| d.to_string()).unwrap_or_default(),
            }),
        };
        let mut rule = self.rule(&RuleRow {
            id: format!("schedule-rule-{}", row.id),
            owner: Some(row.id.clone()),
            rule: RuleInput {
                r#match: Match::All,
                conditions,
                actions: vec![action],
            },
        });
        rule.editable = row.next_due.is_some();
        rule
    }

    pub(super) fn apply_rule_schedule(
        &mut self,
        owner: Option<&str>,
        input: &RuleInput,
    ) -> Outcome<Option<String>> {
        let Some(RuleRecurring::Schedule {
            name,
            cadence,
            next_due,
        }) = input.actions.iter().find_map(|a| a.recurring.as_ref())
        else {
            return if owner.is_some() {
                Err(BackendError::invalid(
                    "Keep the action for the item this rule owns",
                ))
            } else {
                Ok(None)
            };
        };
        check_name(name.as_deref())?;
        self.ensure_free_schedule_name(name.as_deref(), owner.unwrap_or_default())?;
        let date = next_due
            .parse()
            .map_err(|_| BackendError::invalid("Enter a valid date"))?;
        if *cadence == RecurringCadence::Other
            && !self.recurring.iter().any(|r| {
                Some(r.id.as_str()) == owner && r.cadence == *cadence && r.next_due == Some(date)
            })
        {
            return Err(BackendError::invalid(
                "Choose a supported cadence to change dates",
            ));
        }
        let id = owner
            .map(str::to_owned)
            .unwrap_or_else(|| self.new_id("rec"));
        let exact = |field| {
            input
                .conditions
                .iter()
                .find(|c| c.field == field && c.op == ConditionOp::Is)
                .map(|c| c.value.clone())
        };
        let amount = input
            .conditions
            .iter()
            .find(|c| c.field == ConditionField::Amount);
        let low = amount.and_then(|c| c.value.parse().ok()).unwrap_or(0);
        let high = amount
            .and_then(|c| c.value_to.as_deref()?.parse().ok())
            .unwrap_or(low);
        let any = exact(ConditionField::ScheduledDate).as_deref() == Some("any");
        if let Some(i) = self.recurring.iter_mut().find(|r| r.id == id) {
            if i.cadence != *cadence || i.next_due != Some(date) {
                i.anchor = date;
                i.cadence = *cadence;
                i.next_due = Some(date);
            }
            i.name.clone_from(name);
            i.any_date = any;
            i.payee_id = exact(ConditionField::Payee);
            i.account_id = exact(ConditionField::Account);
            i.low = low;
            i.high = high;
        } else {
            self.recurring.push(RecurringRow {
                id: id.clone(),
                name: name.clone(),
                payee_id: exact(ConditionField::Payee),
                account_id: exact(ConditionField::Account),
                category_id: None,
                cadence: *cadence,
                low,
                high,
                anchor: date,
                next_due: Some(date),
                status: RecurringStatus::Active,
                set_aside: false,
                any_date: any,
                origin: "manual",
                made: clock().today,
                links: Vec::new(),
                price_changes: Vec::new(),
            });
        }
        Ok(Some(id))
    }
}
