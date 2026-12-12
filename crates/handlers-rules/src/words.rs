use fgbudget_config::Locale;
use fgbudget_wire::{ActionData, ActionField, ConditionData, ConditionField, ConditionOp};

use fgbudget_handlers::lookup::Lookup;

/// What stands in a sentence for something only an Actual client can show.
pub(crate) const OTHER_CONDITION: &str = "(a condition set in Actual)";
pub(crate) const OTHER_ACTION: &str = "(an action set in Actual)";

fn quoted(text: &str) -> String {
    format!("\u{201c}{text}\u{201d}")
}

// Minor units as plain money, with the configured fraction and decimal mark. No currency
// mark and no grouping: the sentence stands beside a field that takes the same text.
pub(crate) fn money(text: &str, locale: &Locale) -> String {
    let Ok(minor) = text.parse::<i64>() else {
        return text.to_owned();
    };
    let (sign, magnitude) = (if minor < 0 { "-" } else { "" }, minor.unsigned_abs());
    let places = usize::from(locale.decimal_places);
    if places == 0 {
        return format!("{sign}{magnitude}");
    }
    let unit = 10_u64.pow(u32::from(locale.decimal_places));
    let mark = locale.number_format.decimal_mark();
    let (whole, fraction) = (magnitude / unit, magnitude % unit);
    format!("{sign}{whole}{mark}{fraction:0places$}")
}

fn payee_name(lookup: &Lookup, id: &str) -> String {
    let name = lookup.payees.get(id).map(|payee| payee.name.clone());
    name.unwrap_or_else(|| id.to_owned())
}

/// "Payee is Fernhill Market": ids become names, amounts become money.
pub(crate) fn condition_words(
    condition: &ConditionData,
    lookup: &Lookup,
    locale: &Locale,
) -> String {
    let field = match condition.field {
        ConditionField::Payee => "Payee",
        ConditionField::ImportedPayee => "Bank text",
        ConditionField::Account => "Account",
        ConditionField::Amount => "Amount",
        ConditionField::Notes => "Notes",
        ConditionField::ScheduledDate => {
            return if condition.value == "any" {
                "Any posted date".into()
            } else {
                "Near the scheduled date".into()
            };
        }
    };
    let op = match condition.op {
        ConditionOp::Is => "is",
        ConditionOp::IsApprox => "is approximately",
        ConditionOp::IsNot => "is not",
        ConditionOp::DoesNotContain => "does not contain",
        ConditionOp::StartsWith => "starts with",
        ConditionOp::EndsWith => "ends with",
        ConditionOp::IsBetween => "is between",
        ConditionOp::Contains => "contains",
        ConditionOp::GreaterThan => "is greater than",
        ConditionOp::LessThan => "is less than",
    };
    let value = match condition.field {
        ConditionField::Payee if !matches!(condition.op, ConditionOp::Is | ConditionOp::IsNot) => {
            quoted(&condition.value)
        }
        ConditionField::Payee => payee_name(lookup, &condition.value),
        ConditionField::Account => {
            let name = lookup.account_name(&condition.value);
            name.unwrap_or_else(|| condition.value.clone())
        }
        ConditionField::Amount => {
            let lower = money(&condition.value, locale);
            match &condition.value_to {
                Some(upper) => format!("{lower} and {}", money(upper, locale)),
                None => lower,
            }
        }
        ConditionField::ImportedPayee | ConditionField::Notes | ConditionField::ScheduledDate => {
            quoted(&condition.value)
        }
    };
    format!("{field} {op} {value}")
}

/// "Set category Groceries".
pub(crate) fn action_words(
    action: &ActionData,
    lookup: &Lookup,
    schedules: &super::schedules::Schedules,
) -> String {
    match action.field {
        ActionField::LinkRecurring => match &action.recurring {
            Some(fgbudget_wire::RuleRecurringData::Schedule {
                name,
                cadence,
                next_due,
            }) => {
                use fgbudget_wire::RecurringCadence::*;
                let interval = match cadence {
                    Weekly => "weekly",
                    EveryTwoWeeks => "every two weeks",
                    EveryFourWeeks => "every four weeks",
                    Monthly => "monthly",
                    Quarterly => "quarterly",
                    TwiceAYear => "twice a year",
                    Yearly => "yearly",
                    Other => "custom schedule",
                };
                format!(
                    "Link to recurring item {} ({interval}, next due {next_due})",
                    name.as_deref().unwrap_or("without a name")
                )
            }
            Some(fgbudget_wire::RuleRecurringData::Existing { id }) => {
                let target = schedules.target(id);
                let name = target
                    .and_then(|s| s.row.name.as_deref())
                    .map(str::to_owned)
                    .or_else(|| {
                        target
                            .and_then(|s| {
                                fgbudget_actual_schedules::Terms::read(&s.row.conditions).ok()
                            })
                            .and_then(|terms| terms.payee)
                            .and_then(|id| lookup.payees.get(&id).map(|p| p.name.clone()))
                    });
                format!("Link to recurring item {}", name.as_deref().unwrap_or(id))
            }
            None => "Link to recurring item".into(),
        },
        ActionField::Category => {
            let name = lookup.category_name(&action.value);
            let name = name.unwrap_or_else(|| super::problems::DELETED.to_owned());
            format!("Set category {name}")
        }
        ActionField::TransferAccount => format!(
            "Transfer with {}",
            lookup
                .account_name(&action.value)
                .unwrap_or_else(|| action.value.clone())
        ),
        ActionField::Payee => format!("Set payee {}", payee_name(lookup, &action.value)),
        ActionField::Notes => format!("Set notes {}", quoted(&action.value)),
        ActionField::Cleared if action.value == "true" => "Mark cleared".to_owned(),
        ActionField::Cleared => "Mark uncleared".to_owned(),
    }
}
