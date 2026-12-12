use fgbudget_categorizer::clean;
use fgbudget_queries::is_id;
use fgbudget_reference::JobRule;

use crate::JobError;

/// The most rules one job takes, and the length bounds of a rule's words.
pub const MAX_RULES: usize = 20;
pub const MAX_RULE_CHARS: usize = 100;
const MIN_RULE_CHARS: usize = 2;

/// Rules as asked for: words cleaned to one lower-case line of 2 to 100 characters, and a
/// category id in the shape ids take. Whether the budget has the category is checked apart.
pub fn clean_rules(raw: Vec<JobRule>) -> Result<Vec<JobRule>, JobError> {
    if raw.len() > MAX_RULES {
        return Err(JobError::Invalid("a job has at most 20 rules"));
    }
    raw.into_iter()
        .map(|rule| {
            let contains = clean(&rule.contains, MAX_RULE_CHARS + 1).to_lowercase();
            let count = contains.chars().count();
            if !(MIN_RULE_CHARS..=MAX_RULE_CHARS).contains(&count) {
                return Err(JobError::Invalid("a rule's words are 2 to 100 characters"));
            }
            if !is_id(&rule.category_id) {
                return Err(JobError::Invalid("a rule names a category by its id"));
            }
            Ok(JobRule {
                contains,
                category_id: rule.category_id,
            })
        })
        .collect()
}

/// The category of the first rule whose words the line holds, without regard to case.
pub fn rule_category<'a>(rules: &'a [JobRule], line: &str) -> Option<&'a str> {
    let lower = line.to_lowercase();
    rules
        .iter()
        .find(|rule| lower.contains(rule.contains.as_str()))
        .map(|rule| rule.category_id.as_str())
}
