use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use fgbudget_webui_hook_resource::PAGE_STEP;
use fgbudget_webui_model::{
    ActionField, Backend, BackendError, ConditionField, ConditionOp, Listing, Rule, read_listing,
};
use fgbudget_webui_model_fixture::FixtureBackend;

use crate::draft::{blank_action, blank_condition, set_action, set_field, start};
use crate::list::count_line;

/// The first `limit` rules whose wording holds `search`, a page at a time as the page reads them.
async fn listed(
    backend: Rc<dyn Backend>,
    search: &str,
    limit: u32,
) -> Result<Listing<Rule>, BackendError> {
    read_listing(limit, |page| backend.rules_page(search, page)).await
}

#[test]
fn a_new_rule_starts_with_one_empty_condition_and_action_and_says_what_is_missing() {
    let mut rule = start(None);
    assert_eq!((rule.conditions.len(), rule.actions.len()), (1, 1));
    assert_eq!(rule.problem(), Some("Every condition needs a value"));
    rule.conditions[0].value = "Fernhill Market".into();
    assert_eq!(rule.problem(), Some("Every action needs a value"));
    rule.actions[0].value = "cat-groceries".into();
    assert_eq!(rule.problem(), None);
    rule.conditions.clear();
    assert_eq!(rule.problem(), Some("Add a condition"));
}

#[test]
fn changing_a_field_keeps_only_an_operator_and_value_that_still_mean_something() {
    let mut condition = blank_condition();
    condition.value = "Fernhill Market".into();
    set_field(&mut condition, ConditionField::Payee);
    assert_eq!(condition.value, "Fernhill Market");
    set_field(&mut condition, ConditionField::Amount);
    assert_eq!(
        (condition.op, condition.value.as_str()),
        (ConditionOp::Is, "")
    );
    condition.op = ConditionOp::GreaterThan;
    set_field(&mut condition, ConditionField::Notes);
    assert_eq!(condition.op, ConditionOp::Contains);

    let mut action = blank_action();
    set_action(&mut action, ActionField::Cleared);
    assert_eq!(action.value, "true");
    set_action(&mut action, ActionField::Notes);
    assert_eq!(action.value, "");
}

fn now<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
    }
}

#[test]
fn the_rule_list_grows_by_steps_and_a_search_narrows_it_on_the_backend() {
    let backend: Rc<dyn Backend> = Rc::new(FixtureBackend::large());
    let first = now(listed(backend.clone(), "", PAGE_STEP)).unwrap();
    assert_eq!((first.items.len(), first.has_more), (50, true));
    assert_eq!(
        count_line(first.items.len(), first.has_more),
        "The first 50"
    );
    let all = now(listed(backend.clone(), "", 1_000)).unwrap();
    assert!(all.items.len() > 100 && !all.has_more);
    assert_eq!(all.items[..50], first.items[..]);
    let found = now(listed(backend.clone(), "  fernhill ", PAGE_STEP)).unwrap();
    assert_eq!(count_line(found.items.len(), found.has_more), "1 rule");
    let none = now(listed(backend, "no rule says this", PAGE_STEP)).unwrap();
    assert!(none.items.is_empty() && !none.has_more);
}
