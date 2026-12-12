use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationErrors};

use crate::checks::{check_id, check_line, done};
use crate::validate::{invalid, validate_id, validate_search};
use crate::{ReferenceLifespan, ReferenceRuleData, ReferenceSource, ReferenceState};

const MAX_TITLE_CHARS: usize = 120;
const MAX_FILE_NAME_CHARS: usize = 255;
/// The ceiling of `reference.max_document_chars`; the server holds a document to its own.
const MAX_TEXT_CHARS: usize = 1_000_000;
const MAX_TERMS: usize = 10;
const MAX_TERM_CHARS: usize = 60;
const MAX_RULES: usize = 20;
const MAX_RULE_CHARS: usize = 100;
const MAX_PAYEE_CHARS: usize = 200;
const MAX_AMOUNT: i64 = 100_000_000_000;

fn is_day(day: &str) -> bool {
    let bytes = day.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(at, byte)| match at {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

fn check_day(errors: &mut ValidationErrors, field: &'static str, day: Option<&str>) {
    if day.is_some_and(|day| !is_day(day)) {
        errors.add(field, invalid("A day is written YYYY-MM-DD"));
    }
}

fn check_text_size(errors: &mut ValidationErrors, text: &str) {
    if text.trim().is_empty() || text.chars().count() > MAX_TEXT_CHARS {
        errors.add(
            "text",
            invalid("Paste or upload the text, at most the server's limit"),
        );
    }
}

fn check_terms(errors: &mut ValidationErrors, terms: &[String]) {
    let is_bad = |term: &String| term.chars().count() > MAX_TERM_CHARS;
    if terms.len() > MAX_TERMS || terms.iter().any(is_bad) {
        errors.add(
            "context_terms",
            invalid("At most 10 context terms of up to 60 characters"),
        );
    }
}

/// `POST /reference`: pasted or imported text for review and storage.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceStoreData {
    pub title: String,
    pub source: ReferenceSource,
    /// Needed for `upload`: a `.txt`, `.csv` or `.tsv` name.
    #[serde(default)]
    pub file_name: Option<String>,
    pub text: String,
    pub lifespan: ReferenceLifespan,
    /// `YYYY-MM-DD`, for `until` only.
    #[serde(default)]
    pub until: Option<String>,
    #[serde(default)]
    pub context_terms: Vec<String>,
}

impl Validate for ReferenceStoreData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        check_line(&mut errors, "title", Some(&self.title), MAX_TITLE_CHARS);
        check_line(
            &mut errors,
            "file_name",
            self.file_name.as_deref(),
            MAX_FILE_NAME_CHARS,
        );
        if (self.source == ReferenceSource::Upload) != self.file_name.is_some() {
            errors.add(
                "file_name",
                invalid("An upload has a file name and a paste has none"),
            );
        }
        check_text_size(&mut errors, &self.text);
        check_day(&mut errors, "until", self.until.as_deref());
        check_terms(&mut errors, &self.context_terms);
        done(errors)
    }
}

/// `PATCH /reference/documents/{id}`: what is given replaces; a new lifespan uses a done
/// document again.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceUpdateData {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub lifespan: Option<ReferenceLifespan>,
    /// With `lifespan: until`.
    #[serde(default)]
    pub until: Option<String>,
    #[serde(default)]
    pub context_terms: Option<Vec<String>>,
}

impl Validate for ReferenceUpdateData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        check_line(&mut errors, "title", self.title.as_deref(), MAX_TITLE_CHARS);
        if let Some(text) = &self.text {
            check_text_size(&mut errors, text);
        }
        check_day(&mut errors, "until", self.until.as_deref());
        if self.until.is_some() && self.lifespan.is_none() {
            errors.add("until", invalid("A day comes with its lifespan"));
        }
        if let Some(terms) = &self.context_terms {
            check_terms(&mut errors, terms);
        }
        done(errors)
    }
}

/// `POST /reference/documents/{id}/jobs`: the scope and rules of one run.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceJobStoreData {
    /// `YYYY-MM-DD`, both included, at most 366 days apart.
    pub from: String,
    pub to: String,
    /// One on-budget account; none is all of them.
    #[serde(default)]
    pub account_id: Option<String>,
    #[serde(default)]
    pub include_categorized: bool,
    #[serde(default)]
    pub use_model: bool,
    #[serde(default)]
    pub rules: Vec<ReferenceRuleData>,
}

impl Validate for ReferenceJobStoreData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        check_day(&mut errors, "from", Some(&self.from));
        check_day(&mut errors, "to", Some(&self.to));
        check_id(&mut errors, "account_id", self.account_id.as_deref());
        if self.account_id.as_deref() == Some("") {
            errors.add(
                "account_id",
                invalid("Leave the account out for all of them"),
            );
        }
        if self.rules.len() > MAX_RULES {
            errors.add("rules", invalid("A job has at most 20 rules"));
        }
        for rule in &self.rules {
            let count = rule.contains.trim().chars().count();
            if !(2..=MAX_RULE_CHARS).contains(&count) || rule.contains.chars().any(char::is_control)
            {
                errors.add("rules", invalid("A rule's words are 2 to 100 characters"));
            }
            if let Err(error) = validate_id(&rule.category_id) {
                errors.add("rules", error);
            }
        }
        done(errors)
    }
}

/// `GET /reference/page`: newest first, by state, or with a text in the title.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferencePageQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ReferenceState>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub search: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

impl ReferencePageQuery {
    /// The text to find, or none when it is blank.
    pub fn wanted(&self) -> Option<&str> {
        Some(self.search.trim()).filter(|text| !text.is_empty())
    }
}

impl Validate for ReferencePageQuery {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        if let Err(error) = validate_search(&self.search) {
            errors.add("search", error);
        }
        if self.size == Some(0) {
            errors.add("size", invalid("size is at least 1"));
        }
        let is_bad_after = |after: &String| after.is_empty() || after.len() > 2048;
        if self.after.as_ref().is_some_and(is_bad_after) {
            errors.add("after", invalid("after is a page's next"));
        }
        done(errors)
    }
}

/// `POST /reference/context`: a transaction as a question would describe it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceContextTestData {
    pub payee: String,
    /// Signed minor units.
    pub amount: i64,
    /// `YYYY-MM-DD`.
    pub date: String,
}

impl Validate for ReferenceContextTestData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        check_line(&mut errors, "payee", Some(&self.payee), MAX_PAYEE_CHARS);
        if self.payee.trim().is_empty() {
            errors.add("payee", invalid("Name the payee"));
        }
        if !(-MAX_AMOUNT..=MAX_AMOUNT).contains(&self.amount) {
            errors.add("amount", invalid("The amount is out of range"));
        }
        check_day(&mut errors, "date", Some(&self.date));
        done(errors)
    }
}
