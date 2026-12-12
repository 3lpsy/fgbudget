use fgbudget_webui_model::{
    Id, MAX_MAIL_CONDITIONS, MailActions, MailCondition, MailConditionKind, MailMessage,
    MailReader, MailRule, MailRuleInput, MailRulePatch,
};

/// What the rule sheet holds, as typed. An empty id chooses nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuleDraft {
    pub name: String,
    pub conditions: Vec<MailCondition>,
    pub ignore: bool,
    pub payee_id: String,
    pub category_id: String,
    pub account_id: String,
    pub reader: MailReader,
}

fn condition(kind: MailConditionKind, value: &str) -> MailCondition {
    MailCondition {
        kind,
        value: value.to_owned(),
    }
}

fn chosen(id: &str) -> Option<Id> {
    Some(id.trim().to_owned()).filter(|id| !id.is_empty())
}

impl RuleDraft {
    pub fn blank() -> Self {
        Self {
            name: String::new(),
            conditions: vec![condition(MailConditionKind::SenderIs, "")],
            ignore: false,
            payee_id: String::new(),
            category_id: String::new(),
            account_id: String::new(),
            reader: MailReader::Auto,
        }
    }

    pub fn of_rule(rule: &MailRule) -> Self {
        let actions = &rule.actions;
        Self {
            name: rule.name.clone(),
            conditions: rule.conditions.clone(),
            ignore: actions.ignore,
            payee_id: actions.payee_id.clone().unwrap_or_default(),
            category_id: actions.category_id.clone().unwrap_or_default(),
            account_id: actions.account_id.clone().unwrap_or_default(),
            reader: actions.reader,
        }
    }

    /// "Make a rule" from a message: its sender, and its subject.
    pub fn of_message(message: &MailMessage) -> Self {
        let mut conditions = Vec::new();
        conditions.extend(
            message
                .sender
                .as_deref()
                .map(|sender| condition(MailConditionKind::SenderIs, sender)),
        );
        let subject = message.subject.trim();
        if !subject.is_empty() {
            conditions.push(condition(MailConditionKind::SubjectContains, subject));
        }
        if conditions.is_empty() {
            conditions.push(condition(MailConditionKind::SenderIs, ""));
        }
        Self {
            name: format!("From {}", message.from_words()),
            conditions,
            ..Self::blank()
        }
    }

    pub fn add_condition(&mut self) {
        if self.conditions.len() < MAX_MAIL_CONDITIONS {
            let kind = MailConditionKind::SubjectContains;
            self.conditions.push(condition(kind, ""));
        }
    }

    /// The conditions as the server takes them, or why not.
    pub fn checked_conditions(&self) -> Result<Vec<MailCondition>, &'static str> {
        let trimmed: Vec<MailCondition> = self
            .conditions
            .iter()
            .map(|held| condition(held.kind, held.value.trim()))
            .collect();
        if trimmed.is_empty() || trimmed.len() > MAX_MAIL_CONDITIONS {
            return Err("A rule has 1 to 10 conditions");
        }
        if trimmed.iter().any(|held| held.value.is_empty()) {
            return Err("Fill in every condition");
        }
        if trimmed.iter().any(|held| held.value.chars().count() > 200) {
            return Err("A condition is 200 characters at most");
        }
        Ok(trimmed)
    }

    /// What the rule does. One that ignores sets nothing else.
    pub fn actions(&self) -> MailActions {
        if self.ignore {
            return MailActions {
                ignore: true,
                ..MailActions::default()
            };
        }
        MailActions {
            ignore: false,
            payee_id: chosen(&self.payee_id),
            category_id: chosen(&self.category_id),
            account_id: chosen(&self.account_id),
            reader: self.reader,
        }
    }

    fn checked_name(&self) -> Result<String, &'static str> {
        let name = self.name.trim();
        match name.chars().count() {
            0 => Err("Enter a name"),
            1..=100 => Ok(name.to_owned()),
            _ => Err("A name is 100 characters at most"),
        }
    }

    pub fn input(&self) -> Result<MailRuleInput, &'static str> {
        Ok(MailRuleInput {
            name: self.checked_name()?,
            conditions: self.checked_conditions()?,
            actions: self.actions(),
            position: None,
        })
    }

    /// Only what differs from `rule`; nothing when nothing does.
    pub fn patch(&self, rule: &MailRule) -> Result<MailRulePatch, &'static str> {
        let (name, conditions) = (self.checked_name()?, self.checked_conditions()?);
        let actions = self.actions();
        Ok(MailRulePatch {
            name: (name != rule.name).then_some(name),
            conditions: (conditions != rule.conditions).then_some(conditions),
            actions: (actions != rule.actions).then_some(actions),
        })
    }
}

/// A rule as a sentence: `When the sender is a@b.test, file it under Pets.` `name_of` turns
/// a payee, category or account id into its name.
pub(crate) fn sentence(
    conditions: &[MailCondition],
    actions: &MailActions,
    name_of: impl Fn(&str) -> String,
) -> String {
    let when: Vec<String> = conditions
        .iter()
        .map(|held| format!("{} \"{}\"", held.kind.phrase(), held.value))
        .collect();
    let mut then: Vec<String> = Vec::new();
    if actions.ignore {
        then.push("ignore it".to_owned());
    }
    let named = |id: &Option<Id>| id.as_deref().map(&name_of);
    then.extend(named(&actions.payee_id).map(|name| format!("pay {name}")));
    then.extend(named(&actions.category_id).map(|name| format!("file it under {name}")));
    then.extend(named(&actions.account_id).map(|name| format!("put it in {name}")));
    match (actions.ignore, actions.reader) {
        (false, MailReader::Patterns) => then.push("read it by patterns only".to_owned()),
        (false, MailReader::Model) => then.push("read it with the model".to_owned()),
        _ => {}
    }
    if then.is_empty() {
        then.push("read it as usual".to_owned());
    }
    format!("When {}, {}.", when.join(" and "), then.join(", "))
}
