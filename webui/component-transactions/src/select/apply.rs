use fgbudget_webui_component_kit::PickOption;
use fgbudget_webui_model::{
    Action, ActionField, BulkAction, BulkDone, BulkInput, CommonPayee, Condition, ConditionField,
    ConditionOp, Id, Match, RuleInput, Transaction, done_words,
};
use fgbudget_webui_provider_backend::{Api, ToastAction};

/// The picker's value for taking the category off.
pub(crate) const NO_CATEGORY: &str = "-";

/// How the toast starts after an action: `Categorized`, as in `Categorized 46`.
pub(crate) fn verb(action: &BulkAction) -> &'static str {
    match action {
        BulkAction::SetCategory { category_id: None } => "Took the category off",
        BulkAction::SetCategory { .. } => "Categorized",
        BulkAction::SetPayee { .. } => "Set the payee of",
        BulkAction::SetCleared { cleared: true } => "Cleared",
        BulkAction::SetCleared { cleared: false } => "Uncleared",
        BulkAction::Delete => "Deleted",
        BulkAction::Restore { .. } => "Put back",
    }
}

/// What the bar says is selected.
pub(crate) fn count_line(count: usize, is_everything: bool) -> String {
    match (is_everything, count) {
        (true, _) => "Everything that matches is selected".to_owned(),
        (false, 0) => "Select rows".to_owned(),
        (false, count) => format!("{count} selected"),
    }
}

/// Whether the two selected rows are money out of one account and into another, neither a
/// transfer yet: such a pair is linked as one transfer, where any other pair is merged.
pub(crate) fn is_transfer_pair(picked: &[Id], shown: &[Transaction]) -> bool {
    let rows: Vec<&Transaction> = shown
        .iter()
        .filter(|row| picked.contains(&row.id))
        .collect();
    match rows.as_slice() {
        [one, other] if picked.len() == 2 => {
            one.account_id != other.account_id
                && one.amount.signum() * other.amount.signum() == -1
                && !one.is_transfer()
                && !other.is_transfer()
        }
        _ => false,
    }
}

/// A rule the selection's one payee could get: the payee, the category's id and its name.
pub(crate) type Always = (CommonPayee, Id, String);

/// After a recategorize of rows that share a payee: what "Always do this" would make.
pub(crate) fn always_after(
    action: &BulkAction,
    done: &BulkDone,
    categories: &[PickOption],
) -> Option<Always> {
    let BulkAction::SetCategory {
        category_id: Some(id),
    } = action
    else {
        return None;
    };
    let payee = done.common_payee.clone()?;
    let name = categories.iter().find(|option| option.value == *id)?;
    Some((payee, id.clone(), name.label.clone()))
}

pub(crate) fn always_rule(payee_id: &str, category_id: &str) -> RuleInput {
    RuleInput {
        r#match: Match::All,
        conditions: vec![Condition {
            value_to: None,
            field: ConditionField::Payee,
            op: ConditionOp::Is,
            value: payee_id.to_owned(),
        }],
        actions: vec![Action {
            recurring: None,
            field: ActionField::Category,
            value: category_id.to_owned(),
        }],
    }
}

/// Says what an action did, with the Undo that writes the old values back in one call.
pub(crate) fn done_toast(api: Api, action: &BulkAction, done: &BulkDone) {
    let text = done_words(verb(action), done.applied, &done.skipped);
    if done.previous.is_empty() {
        api.toast(text);
        return;
    }
    let rows = done.previous.clone();
    let undo = ToastAction::new("Undo", move || {
        let backend = api.backend();
        let input = BulkInput {
            ids: Vec::new(),
            filter: None,
            action: BulkAction::Restore { rows: rows.clone() },
        };
        api.run(
            async move { backend.bulk_transactions(input).await },
            move |back| {
                api.toast(done_words("Put back", back.applied, &back.skipped));
            },
        );
    });
    api.offer(text, undo);
}
