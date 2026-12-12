use crate::parts::Choices;
use fgbudget_webui_component_kit::Picks;
use fgbudget_webui_model::{Action, ActionField, Condition, ConditionField, RuleRecurring};
use fgbudget_webui_money::amount;

fn picked(list: &Picks, value: &str) -> String {
    list.iter()
        .find(|o| o.value == value)
        .map_or_else(|| value.to_owned(), |o| o.label.clone())
}

fn money(text: &str) -> String {
    text.parse().map(amount).unwrap_or_else(|_| text.to_owned())
}

pub(crate) fn condition_sentence(condition: &Condition, choices: &Choices) -> String {
    let value = match condition.field {
        ConditionField::ScheduledDate => {
            return if condition.value == "any" {
                "On any date"
            } else {
                "Near the scheduled date"
            }
            .to_owned();
        }
        ConditionField::Payee if !condition.op.is_text_match() => {
            picked(&choices.payees, &condition.value)
        }
        ConditionField::Account => choices
            .accounts
            .iter()
            .find(|(id, _)| id == &condition.value)
            .map_or_else(|| condition.value.clone(), |(_, s)| s.clone()),
        ConditionField::Amount => {
            let low = money(&condition.value);
            if let Some(high) = &condition.value_to {
                format!("{low} and {}", money(high))
            } else {
                low
            }
        }
        _ => condition.value.clone(),
    };
    format!(
        "{} {} {}",
        condition.field.label(),
        condition.op.label(),
        if value.is_empty() { "…" } else { &value }
    )
}

pub(crate) fn action_sentence(action: &Action, choices: &Choices, has_date: bool) -> String {
    let value = match action.field {
        ActionField::LinkRecurring => match &action.recurring {
            Some(RuleRecurring::Existing { id }) if !id.is_empty() => {
                picked(&choices.schedules, id)
            }
            Some(RuleRecurring::Schedule {
                name,
                cadence,
                next_due,
            }) => {
                let when = if next_due.is_empty() {
                    String::new()
                } else {
                    let date = next_due
                        .parse::<fgbudget_webui_model::Date>()
                        .map(fgbudget_webui_model::Date::for_input)
                        .unwrap_or_else(|_| next_due.clone());
                    format!(", {date}")
                };
                format!(
                    "{} ({cadence}{when})",
                    name.as_deref().unwrap_or("item with this payee"),
                    cadence = cadence.label()
                )
            }
            _ => "…".to_owned(),
        },
        ActionField::Category => picked(&choices.categories, &action.value),
        ActionField::Payee => picked(&choices.payees, &action.value),
        ActionField::TransferAccount => choices
            .transfer_accounts
            .iter()
            .find(|(id, _)| id == &action.value)
            .map_or_else(|| action.value.clone(), |(_, a)| a.clone()),
        ActionField::Notes => action.value.clone(),
        ActionField::Cleared => {
            return if action.value == "false" {
                "Mark uncleared"
            } else {
                "Mark cleared"
            }
            .to_owned();
        }
    };
    let timing = if !has_date && action.field == ActionField::LinkRecurring {
        " near the scheduled date"
    } else {
        ""
    };
    format!(
        "{} {}{timing}",
        action.field.label(),
        if value.is_empty() { "…" } else { &value }
    )
}
