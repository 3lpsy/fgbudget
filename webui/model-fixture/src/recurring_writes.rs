//! Adding and deleting recurring items, and the checks every write shares, refused where the
//! server refuses.
use fgbudget_actual_math as math;

use crate::recurring_rows::{RecurringRow, SuggestionState, on_or_after};
use crate::seed::clock;
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, Date, Id, RecurringCadence, RecurringDetail, RecurringInput, RecurringStatus,
};

const MOST_NAME: usize = 255;

pub(super) fn check_name(name: Option<&str>) -> Outcome {
    let is_bad = name
        .is_some_and(|name| name.chars().count() > MOST_NAME || name.chars().any(char::is_control));
    if is_bad {
        Err(BackendError::invalid("A name is at most 255 characters"))
    } else {
        Ok(())
    }
}

/// The range from one amount or both ends, lowest first: not zero, on one side of zero.
pub(super) fn range_of(
    amount: Option<i64>,
    low: Option<i64>,
    high: Option<i64>,
) -> Outcome<Option<(i64, i64)>> {
    if low.is_some() != high.is_some() {
        return Err(BackendError::invalid("A range has both ends"));
    }
    let (low, high) = match (amount, low, high) {
        (Some(_), Some(_), _) => {
            return Err(BackendError::invalid(
                "Give one amount or a range, not both",
            ));
        }
        (Some(amount), ..) => (amount, amount),
        (None, Some(low), Some(high)) => (low.min(high), low.max(high)),
        _ => return Ok(None),
    };
    let is_sided = (low < 0) == (high < 0) && low != 0 && high != 0;
    let is_sized = low.unsigned_abs() <= math::MAX_AMOUNT.unsigned_abs()
        && high.unsigned_abs() <= math::MAX_AMOUNT.unsigned_abs();
    if is_sided && is_sized {
        Ok(Some((low, high)))
    } else {
        Err(BackendError::invalid(
            "An amount is not zero, and a range stays on one side of zero",
        ))
    }
}

fn given(id: Option<&Id>) -> Option<Id> {
    id.filter(|id| !id.is_empty()).cloned()
}

/// What a new item starts from besides the fields given: a transaction or a suggestion.
#[derive(Default)]
struct Source {
    payee: Option<Id>,
    account: Option<Id>,
    category: Option<Id>,
    range: Option<(i64, i64)>,
    /// The day of the last charge it rests on, which paid its own date.
    seen: Option<Date>,
    links: Vec<Id>,
    suggestion: Option<Id>,
}

impl State {
    fn source(&self, input: &RecurringInput) -> Outcome<Source> {
        if let Some(id) = input.transaction_id.as_deref() {
            let row = self.transactions.iter().find(|row| row.id == id);
            let row = row.ok_or(BackendError::NotFound)?;
            return Ok(Source {
                payee: row.payee_id.clone(),
                account: Some(row.account_id.clone()),
                category: row.category_id.clone(),
                range: (row.amount != 0).then_some((row.amount, row.amount)),
                seen: Some(row.date),
                links: vec![row.id.clone()],
                suggestion: None,
            });
        }
        let Some(id) = input.suggestion_id.as_deref() else {
            return Ok(Source::default());
        };
        let open = self
            .recurring_suggestions
            .iter()
            .find(|row| row.suggestion.id == id && row.state == SuggestionState::Open);
        let found = &open.ok_or(BackendError::NotFound)?.suggestion;
        let (low, high) = (found.amount_low, found.amount_high);
        let range = if low == high {
            (found.amount, found.amount)
        } else {
            (low.min(high), low.max(high))
        };
        Ok(Source {
            payee: Some(found.payee_id.clone()),
            account: Some(found.account_id.clone()),
            category: None,
            range: Some(range),
            seen: Some(found.last),
            links: self.existing(&found.transaction_ids),
            suggestion: Some(found.id.clone()),
        })
    }

    /// The ids of `ids` that name a transaction of the budget.
    pub(super) fn existing(&self, ids: &[Id]) -> Vec<Id> {
        let is_kept = |id: &&Id| self.transactions.iter().any(|row| row.id == **id);
        ids.iter().filter(is_kept).cloned().collect()
    }

    /// Takes the transactions from whichever item has them: each is linked to one at most.
    pub(super) fn unlink(&mut self, ids: &[Id]) {
        for row in &mut self.recurring {
            row.links.retain(|id| !ids.contains(id));
        }
    }

    pub(super) fn ensure_known(
        &self,
        payee: Option<&str>,
        account: Option<&str>,
        category: Option<&str>,
    ) -> Outcome {
        let is_payee = payee.is_none_or(|id| self.payee_name(id).is_some());
        let is_account = account.is_none_or(|id| self.account_name(id).is_some());
        let is_category = category.is_none_or(|id| self.category_name(id).is_some());
        if is_payee && is_account && is_category {
            Ok(())
        } else {
            Err(BackendError::NotFound)
        }
    }

    /// An own name is unique among the budget's schedules, as Actual keeps it.
    pub(super) fn ensure_free_schedule_name(&self, name: Option<&str>, except: &str) -> Outcome {
        let taken = name.is_some_and(|name| {
            let mut others = self.recurring.iter().filter(|row| row.id != except);
            others.any(|row| row.name.as_deref() == Some(name))
        });
        if taken {
            Err(BackendError::Conflict(
                "A schedule has this name".to_owned(),
            ))
        } else {
            Ok(())
        }
    }

    pub fn add_recurring(&mut self, input: RecurringInput) -> Outcome<RecurringDetail> {
        check_name(input.name.as_deref())?;
        if input.transaction_id.is_some() && input.suggestion_id.is_some() {
            return Err(BackendError::invalid(
                "Start from a transaction or a suggestion",
            ));
        }
        let cadence = input
            .cadence
            .filter(|cadence| *cadence != RecurringCadence::Other);
        let cadence = cadence.ok_or_else(|| BackendError::invalid("Choose how often it recurs"))?;
        let range = range_of(input.amount, input.amount_low, input.amount_high)?;
        let from = self.source(&input)?;
        let payee = given(input.payee_id.as_ref()).or(from.payee);
        let payee = payee.ok_or_else(|| BackendError::invalid("A recurring item needs a payee"))?;
        let account = given(input.account_id.as_ref()).or(from.account);
        let category = given(input.category_id.as_ref()).or(from.category);
        self.ensure_known(Some(&payee), account.as_deref(), category.as_deref())?;
        let range = range.or(from.range);
        let (low, high) =
            range.ok_or_else(|| BackendError::invalid("A recurring item needs an amount"))?;
        let today = clock().today;
        let anchor = input.start.or(from.seen).unwrap_or(today);
        // A charge already seen pays its own date: the next one is due after it.
        let due_from = from
            .seen
            .map_or(anchor, |seen| Date::from_days(seen.days() + 1));
        let name = input.name.as_deref().map(str::trim);
        let name = name.filter(|name| !name.is_empty());
        self.ensure_free_schedule_name(name, "")?;
        let id = self.new_id("rec");
        self.unlink(&from.links);
        self.recurring.push(RecurringRow {
            id: id.clone(),
            name: name.map(str::to_owned),
            payee_id: Some(payee),
            account_id: account,
            category_id: category,
            cadence,
            low,
            high,
            anchor,
            next_due: on_or_after(cadence, anchor, due_from),
            status: RecurringStatus::Active,
            set_aside: input.set_aside.unwrap_or(false),
            any_date: input.any_date.unwrap_or(false),
            origin: if from.suggestion.is_some() {
                "detected"
            } else {
                "manual"
            },
            made: today,
            links: from.links,
            price_changes: Vec::new(),
        });
        let confirmed = from.suggestion.as_deref();
        for row in &mut self.recurring_suggestions {
            if Some(row.suggestion.id.as_str()) == confirmed {
                row.state = SuggestionState::Confirmed;
            }
        }
        self.recurring_detail(&id)
    }

    /// Deletes the item; its transactions stay, linked to nothing.
    pub fn delete_recurring(&mut self, id: &str) -> Outcome {
        let at = self
            .recurring
            .iter()
            .position(|row| row.id == id)
            .ok_or(BackendError::NotFound)?;
        if self.rules.iter().flat_map(|r|&r.rule.actions).any(|action|
            matches!(&action.recurring, Some(fgbudget_webui_model::RuleRecurring::Existing{id: target}) if target == id)
        ) {
            return Err(BackendError::Conflict("Remove or change the rule that links to this recurring item first".to_owned()));
        }
        self.recurring.remove(at);
        self.rules.retain(|r| r.owner.as_deref() != Some(id));
        Ok(())
    }
}
