//! A rule row to the view type, with its sentence.
use crate::state::{RuleRow, State};
use fgbudget_webui_model::{ActionField, ConditionField, Match, Rule};

impl State {
    /// A rule with its sentence: ids become names, amounts become money.
    pub fn rule(&self, row: &RuleRow) -> Rule {
        let joiner = if row.rule.r#match == Match::All {
            " and "
        } else {
            " or "
        };
        let conditions: Vec<String> = row
            .rule
            .conditions
            .iter()
            .map(|condition| {
                let value = match condition.field {
                    ConditionField::Payee if condition.op.is_text_match() => {
                        format!("“{}”", condition.value)
                    }
                    ConditionField::Payee => self
                        .payee_name(&condition.value)
                        .unwrap_or_else(|| condition.value.clone()),
                    ConditionField::Account => self
                        .account_name(&condition.value)
                        .unwrap_or_else(|| condition.value.clone()),
                    ConditionField::ScheduledDate => if condition.value == "any" {
                        "any date"
                    } else {
                        "near the scheduled date"
                    }
                    .to_owned(),
                    ConditionField::Amount => condition
                        .value
                        .parse()
                        .map(fgbudget_webui_money::amount)
                        .unwrap_or_else(|_| condition.value.clone()),
                    ConditionField::ImportedPayee | ConditionField::Notes => {
                        format!("\u{201c}{}\u{201d}", condition.value)
                    }
                };
                let value = match condition
                    .value_to
                    .as_deref()
                    .and_then(|s| s.parse::<i64>().ok())
                {
                    Some(upper) => format!("{value} and {}", fgbudget_webui_money::amount(upper)),
                    None => value,
                };
                format!(
                    "{} {} {value}",
                    condition.field.label(),
                    condition.op.label()
                )
            })
            .collect();
        let actions: Vec<String> = row
            .rule
            .actions
            .iter()
            .map(|action| match action.field {
                ActionField::LinkRecurring => {
                    let name = match &action.recurring {
                        Some(fgbudget_webui_model::RuleRecurring::Existing { id }) => self
                            .recurring
                            .iter()
                            .find(|r| &r.id == id)
                            .map(|r| self.recurring_name(r)),
                        Some(fgbudget_webui_model::RuleRecurring::Schedule { name, .. }) => {
                            name.clone().or_else(|| {
                                row.owner
                                    .as_deref()
                                    .and_then(|id| self.recurring.iter().find(|r| r.id == id))
                                    .map(|r| self.recurring_name(r))
                            })
                        }
                        None => None,
                    };
                    format!("Link to recurring item {}", name.unwrap_or_default())
                }
                ActionField::Category => format!(
                    "Set category {}",
                    self.category_name(&action.value)
                        .unwrap_or_else(|| action.value.clone())
                ),
                ActionField::TransferAccount => format!(
                    "Transfer with {}",
                    self.account_name(&action.value)
                        .unwrap_or_else(|| action.value.clone())
                ),
                ActionField::Payee => format!(
                    "Set payee {}",
                    self.payee_name(&action.value)
                        .unwrap_or_else(|| action.value.clone())
                ),
                ActionField::Notes => format!("Set notes \u{201c}{}\u{201d}", action.value),
                ActionField::Cleared if action.value == "true" => "Mark cleared".to_owned(),
                ActionField::Cleared => "Mark uncleared".to_owned(),
            })
            .collect();
        Rule {
            recurring_id: row.owner.clone(),
            id: row.id.clone(),
            r#match: row.rule.r#match,
            conditions: row.rule.conditions.clone(),
            actions: row.rule.actions.clone(),
            summary: conditions.join(joiner),
            outcome: actions.join(", "),
            editable: true,
            problems: Vec::new(),
        }
    }
}
