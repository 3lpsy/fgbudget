use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_mail::StoredRule;
use fgbudget_mail_rules::{Actions, ConditionKind, Reader, StoredCondition};
use fgbudget_wire::{
    MailActionsData, MailConditionData, MailConditionKind, MailReader, MailRuleData,
};
use fgbudget_wire_meta::ApiError;

use crate::data::rfc3339;

fn kind_of(kind: MailConditionKind) -> ConditionKind {
    match kind {
        MailConditionKind::SenderIs => ConditionKind::SenderIs,
        MailConditionKind::SenderEndsWith => ConditionKind::SenderEndsWith,
        MailConditionKind::ForwarderIs => ConditionKind::ForwarderIs,
        MailConditionKind::RecipientIs => ConditionKind::RecipientIs,
        MailConditionKind::SubjectContains => ConditionKind::SubjectContains,
        MailConditionKind::SubjectMatches => ConditionKind::SubjectMatches,
    }
}

fn kind_data(kind: ConditionKind) -> MailConditionKind {
    match kind {
        ConditionKind::SenderIs => MailConditionKind::SenderIs,
        ConditionKind::SenderEndsWith => MailConditionKind::SenderEndsWith,
        ConditionKind::ForwarderIs => MailConditionKind::ForwarderIs,
        ConditionKind::RecipientIs => MailConditionKind::RecipientIs,
        ConditionKind::SubjectContains => MailConditionKind::SubjectContains,
        ConditionKind::SubjectMatches => MailConditionKind::SubjectMatches,
    }
}

pub(crate) fn conditions_of(conditions: &[MailConditionData]) -> Vec<StoredCondition> {
    let stored = conditions.iter().map(|condition| StoredCondition {
        kind: kind_of(condition.kind),
        value: condition.value.trim().to_owned(),
    });
    stored.collect()
}

pub(crate) fn actions_of(actions: MailActionsData) -> Actions {
    Actions {
        ignore: actions.ignore,
        payee_id: actions.payee_id,
        category_id: actions.category_id,
        account_id: actions.account_id,
        reader: match actions.reader {
            MailReader::Auto => Reader::Auto,
            MailReader::Patterns => Reader::Patterns,
            MailReader::Model => Reader::Model,
        },
    }
}

pub(crate) fn rule_data(rule: StoredRule) -> MailRuleData {
    let conditions = rule
        .conditions
        .into_iter()
        .map(|condition| MailConditionData {
            kind: kind_data(condition.kind),
            value: condition.value,
        });
    let actions = rule.actions;
    MailRuleData {
        id: rule.id,
        name: rule.name,
        position: rule.position,
        conditions: conditions.collect(),
        actions: MailActionsData {
            ignore: actions.ignore,
            payee_id: actions.payee_id,
            category_id: actions.category_id,
            account_id: actions.account_id,
            reader: match actions.reader {
                Reader::Auto => MailReader::Auto,
                Reader::Patterns => MailReader::Patterns,
                Reader::Model => MailReader::Model,
            },
        },
        created_at: rfc3339(rule.created_at),
        updated_at: rfc3339(rule.updated_at),
    }
}

/// The payee, category and account a rule names must be live in the budget: a payee no
/// transfer, an account open.
pub(crate) async fn ensure_targets(scope: &BudgetScope, actions: &Actions) -> Result<(), ApiError> {
    let is_named =
        actions.payee_id.is_some() || actions.category_id.is_some() || actions.account_id.is_some();
    if !is_named {
        return Ok(());
    }
    let mut budget = scope.open().await?;
    let lookup = Lookup::load(budget.db().await?).await?;
    let payee = actions.payee_id.as_ref().map(|id| lookup.payees.get(id));
    if payee.is_some_and(|payee| payee.is_none_or(|payee| payee.transfer_account.is_some())) {
        return Err(ApiError::not_found("Payee not found"));
    }
    if actions
        .category_id
        .as_ref()
        .is_some_and(|id| !lookup.categories.contains_key(id))
    {
        return Err(ApiError::not_found("Category not found"));
    }
    let account = actions
        .account_id
        .as_ref()
        .map(|id| lookup.accounts.get(id));
    if account.is_some_and(|account| account.is_none_or(|account| account.closed)) {
        return Err(ApiError::not_found("Account not found or closed"));
    }
    Ok(())
}
