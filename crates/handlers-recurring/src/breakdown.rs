use fgbudget_actual_schedules::{Amount, Frequency, Recurs, When};
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::{AppState, lookup::Lookup};
use fgbudget_wire::{RecurringBreakdownData, RecurringRateRow};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{items, shown_name};
use fgbudget_recurring::Item;

pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
) -> Result<ResponseData<RecurringBreakdownData>, ApiError> {
    if !state.recurring.settings.enabled {
        return Ok(ResponseData::from_data(RecurringBreakdownData::default()));
    }
    let mut budget = scope.read().await?;
    let (items, lookup, _) = items(state, &mut budget).await?;
    Ok(ResponseData::from_data(breakdown(&items, &lookup)))
}

pub(crate) fn breakdown(items: &[Item], lookup: &Lookup) -> RecurringBreakdownData {
    let rows = items.iter().filter(|item| item.is_running()).map(|item| {
        let recurs = match &item.when {
            When::Recurs(config) => Recurs::of(config),
            _ => None,
        };
        let rate = recurs.map(|r| {
            (
                match r.frequency {
                    Frequency::Daily => 365,
                    Frequency::Weekly => 52,
                    Frequency::Monthly => 12,
                    Frequency::Yearly => 1,
                },
                r.interval,
            )
        });
        let cadence = recurs.map_or_else(
            || "Custom schedule".to_owned(),
            |r| {
                if r.interval == 1 {
                    r.frequency.as_str().to_owned()
                } else {
                    let unit = match r.frequency {
                        Frequency::Daily => "days",
                        Frequency::Weekly => "weeks",
                        Frequency::Monthly => "months",
                        Frequency::Yearly => "years",
                    };
                    format!("every {} {unit}", r.interval)
                }
            },
        );
        let expected = item
            .amount
            .map(Amount::range)
            .or_else(|| item.last_charge().map(|c| (c.amount, c.amount)));
        (
            RecurringRateRow {
                id: item.id.clone(),
                name: shown_name(item, lookup),
                averages: None,
                is_expense: false,
                is_transfer: item
                    .payee
                    .as_ref()
                    .and_then(|p| lookup.payees.get(p))
                    .is_some_and(|p| p.transfer_account.is_some()),
                is_estimate: !matches!(item.amount, Some(Amount::Is(_))),
                cadence,
                amount_low: expected.map(|p| p.0),
                amount_high: expected.map(|p| p.1),
            },
            rate,
        )
    });
    RecurringBreakdownData::from_rows(rows)
}
