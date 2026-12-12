use fgbudget_webui_model::{Date, MAX_REFERENCE_RULES, ReferenceJobInput, ReferenceRule};

/// The longest range a job covers, in days.
const MAX_RANGE_DAYS: i64 = 366;

/// One rule as typed: the words a line holds and the category it gives.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RuleDraft {
    pub contains: String,
    pub category_id: String,
}

/// What the job form holds, as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct JobDraft {
    pub from: String,
    pub to: String,
    /// Empty for every account.
    pub account_id: String,
    pub include_categorized: bool,
    pub use_model: bool,
    pub rules: Vec<RuleDraft>,
}

impl JobDraft {
    /// The last 30 days, uncategorized only, the model on where the server has one.
    pub fn new(today: Date, is_model_on: bool) -> Self {
        Self {
            from: Date::from_days(today.days() - 30).to_string(),
            to: today.to_string(),
            account_id: String::new(),
            include_categorized: false,
            use_model: is_model_on,
            rules: Vec::new(),
        }
    }

    pub fn is_rule_addable(&self) -> bool {
        self.rules.len() < MAX_REFERENCE_RULES
    }

    /// The job as the server takes it, or why not. A blank rule row is left out.
    pub fn input(&self) -> Result<ReferenceJobInput, &'static str> {
        let from: Date = self.from.trim().parse().map_err(|_| "Pick the first day")?;
        let to: Date = self.to.trim().parse().map_err(|_| "Pick the last day")?;
        if to.days() < from.days() {
            return Err("The last day comes after the first");
        }
        if to.days() - from.days() > MAX_RANGE_DAYS {
            return Err("A job looks at a year at most");
        }
        let mut rules = Vec::new();
        for rule in &self.rules {
            let contains = rule.contains.trim();
            if contains.is_empty() && rule.category_id.is_empty() {
                continue;
            }
            if !(2..=100).contains(&contains.chars().count()) {
                return Err("A rule's words are 2 to 100 characters");
            }
            if rule.category_id.is_empty() {
                return Err("Pick a category for every rule");
            }
            rules.push(ReferenceRule {
                contains: contains.to_owned(),
                category_id: rule.category_id.clone(),
            });
        }
        Ok(ReferenceJobInput {
            from,
            to,
            account_id: Some(self.account_id.clone()).filter(|id| !id.is_empty()),
            include_categorized: self.include_categorized,
            use_model: self.use_model,
            rules,
        })
    }
}
