use crate::{Actions, Condition, Facts, RuleError, StoredCondition};

pub const MAX_CONDITIONS: usize = 10;

/// A rule ready to apply.
#[derive(Debug, Clone)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub conditions: Vec<Condition>,
    pub actions: Actions,
}

fn compiled(conditions: &[StoredCondition]) -> Result<Vec<Condition>, RuleError> {
    if conditions.is_empty() || conditions.len() > MAX_CONDITIONS {
        return Err(RuleError::Conditions);
    }
    conditions.iter().map(Condition::compile).collect()
}

impl Rule {
    pub fn new(
        id: &str,
        name: &str,
        conditions: &[StoredCondition],
        actions: Actions,
    ) -> Result<Self, RuleError> {
        Ok(Self {
            id: id.to_owned(),
            name: name.to_owned(),
            conditions: compiled(conditions)?,
            actions,
        })
    }

    /// A rule from the JSON it is stored as.
    pub fn compile(
        id: &str,
        name: &str,
        conditions: &str,
        actions: &str,
    ) -> Result<Self, RuleError> {
        let conditions: Vec<StoredCondition> =
            serde_json::from_str(conditions).map_err(|_| RuleError::Stored)?;
        let actions: Actions = serde_json::from_str(actions).map_err(|_| RuleError::Stored)?;
        Self::new(id, name, &conditions, actions)
    }

    pub fn is_match(&self, facts: &Facts) -> bool {
        self.conditions
            .iter()
            .all(|condition| condition.is_met(facts))
    }
}

/// The first rule, in the order given, whose conditions all hold.
pub fn pick<'a>(rules: &'a [Rule], facts: &Facts) -> Option<&'a Rule> {
    rules.iter().find(|rule| rule.is_match(facts))
}

/// Which of a drafted rule's conditions hold, in order.
pub fn test(conditions: &[StoredCondition], facts: &Facts) -> Result<Vec<bool>, RuleError> {
    Ok(compiled(conditions)?
        .iter()
        .map(|condition| condition.is_met(facts))
        .collect())
}
