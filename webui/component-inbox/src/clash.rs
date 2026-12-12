//! What "always" finds among the budget's rules for a payee, so the card and the sheet say
//! beforehand what the server's answer will do with them.
use fgbudget_webui_model::{ActionField, ConditionField, ConditionOp, Id, Rule};

/// The rule a payee already has, as "always" sees it.
#[derive(Debug, Clone, PartialEq)]
pub enum Clash {
    /// No rule decides the payee's category: "always" makes one.
    New,
    /// A rule already files the payee under the chosen category: nothing to make.
    Same,
    /// A rule files it under `category_id`. An editable one is moved to the new category;
    /// one only another app can edit stays, and the items are filed without a rule.
    Other { rule: Rule, category_id: Id },
}

/// The category a rule sets when its one listed condition is "payee is `payee_id`".
fn payee_category<'a>(rule: &'a Rule, payee_id: &str) -> Option<&'a str> {
    let [condition] = rule.conditions.as_slice() else {
        return None;
    };
    let is_payee = condition.field == ConditionField::Payee
        && condition.op == ConditionOp::Is
        && condition.value == payee_id;
    let action = rule
        .actions
        .iter()
        .find(|a| a.field == ActionField::Category);
    action.filter(|_| is_payee).map(|a| a.value.as_str())
}

/// What `rules` already say about filing `payee_id` under `category_id`. Without a payee
/// "always" keys its rule on the bank's text, which no rule here is checked against.
pub fn clash(rules: &[Rule], payee_id: Option<&str>, category_id: &str) -> Clash {
    let Some(payee_id) = payee_id else {
        return Clash::New;
    };
    let found: Vec<(&Rule, &str)> = rules
        .iter()
        .filter_map(|rule| Some((rule, payee_category(rule, payee_id)?)))
        .collect();
    // A rule only another app can edit may hold conditions the list leaves out, so it never
    // proves the payee filed; filing it elsewhere it may cover them all, so none goes beside it.
    if found
        .iter()
        .any(|(rule, category)| rule.editable && *category == category_id)
    {
        return Clash::Same;
    }
    let elsewhere = || {
        found
            .iter()
            .filter(|(_, category)| *category != category_id)
    };
    let first = elsewhere()
        .find(|(rule, _)| rule.editable)
        .or_else(|| elsewhere().next());
    match first {
        Some((rule, category)) => Clash::Other {
            rule: (*rule).clone(),
            category_id: (*category).to_owned(),
        },
        None => Clash::New,
    }
}

/// Whether this clash ends with the payee's rule moved to the new category.
pub fn is_move(clash: &Clash) -> bool {
    matches!(clash, Clash::Other { rule, .. } if rule.editable)
}
