use std::collections::HashSet;

use chrono::NaiveDate;

use crate::NumericDates;

/// The most characters one passage holds; a longer line is cut to it.
pub const MAX_PASSAGE_CHARS: usize = 400;
const MIN_WORD_CHARS: usize = 3;
// An amount or a day names one transaction far better than a shared word does.
const WORD_SCORE: u32 = 1;
const EXACT_SCORE: u32 = 2;

fn cut(text: &str, max: usize) -> &str {
    match text.char_indices().nth(max) {
        Some((at, _)) => &text[..at],
        None => text,
    }
}

/// The text's lines grouped at blank lines, each group at most `MAX_PASSAGE_CHARS`.
pub fn passages(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        let line = cut(line.trim(), MAX_PASSAGE_CHARS);
        let is_full = current.chars().count() + line.chars().count() + 1 > MAX_PASSAGE_CHARS;
        if (line.is_empty() || is_full) && !current.is_empty() {
            found.push(std::mem::take(&mut current));
        }
        if !line.is_empty() {
            if !current.is_empty() {
                current.push('\n');
            }
            current.push_str(line);
        }
    }
    if !current.is_empty() {
        found.push(current);
    }
    found
}

/// Lower-case tokens: letters and digits with the `.`, `-` and `/` inside amounts and days.
pub(crate) fn tokens(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '.' | '-' | '/')))
        .map(|token| token.trim_matches(|c| matches!(c, '.' | '-' | '/')))
        .filter(|token| !token.is_empty())
        .map(str::to_lowercase)
}

/// A passage split once into what queries look for, however many of them score it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub text: String,
    tokens: HashSet<String>,
    days: Vec<NaiveDate>,
}

impl Passage {
    /// `dates` is the format the queries that score this passage read days in.
    pub fn new(text: String, dates: NumericDates) -> Self {
        let tokens: HashSet<String> = tokens(&text).collect();
        let days = tokens
            .iter()
            .filter_map(|token| dates.parse(token))
            .collect();
        Self { text, tokens, days }
    }
}

/// What a passage is scored against: a transaction's payee words, amount and day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    words: Vec<String>,
    exact: Vec<String>,
    date: NaiveDate,
    dates: NumericDates,
}

impl Query {
    pub fn new(
        payee: &str,
        amount_minor: Option<i64>,
        date: NaiveDate,
        dates: NumericDates,
    ) -> Self {
        let mut words: Vec<String> = tokens(payee)
            .filter(|word| word.chars().count() >= MIN_WORD_CHARS)
            .filter(|word| word.chars().any(char::is_alphabetic))
            .collect();
        words.dedup();
        let mut exact = Vec::new();
        if let Some(amount) = amount_minor {
            let magnitude = amount.unsigned_abs();
            let (whole, cents) = (magnitude / 100, magnitude % 100);
            exact.push(format!("{whole}.{cents:02}"));
            if cents == 0 {
                exact.push(whole.to_string());
            }
        }
        Self {
            words,
            exact,
            date,
            dates,
        }
    }

    /// How much a passage shares with the transaction; 0 is nothing.
    pub fn score(&self, passage: &str) -> u32 {
        self.score_passage(&Passage::new(passage.to_owned(), self.dates))
    }

    fn score_passage(&self, passage: &Passage) -> u32 {
        let has = |wanted: &&String| passage.tokens.contains(*wanted);
        let words = self.words.iter().filter(has).count();
        let exact = self.exact.iter().filter(has).count();
        let words = u32::try_from(words).unwrap_or(u32::MAX);
        let has_date = passage.days.contains(&self.date);
        let exact = u32::try_from(exact).unwrap_or(u32::MAX) + u32::from(has_date);
        words.saturating_mul(WORD_SCORE) + exact.saturating_mul(EXACT_SCORE)
    }
}

/// The passages that share most with the query, best first and then in order, within
/// `budget` characters. A passage that shares nothing is never picked.
pub fn best<'a>(passages: &'a [Passage], query: &Query, budget: usize) -> Vec<&'a str> {
    let mut scored: Vec<(u32, usize, &str)> = passages
        .iter()
        .enumerate()
        .map(|(at, passage)| (query.score_passage(passage), at, passage.text.as_str()))
        .filter(|(score, _, _)| *score > 0)
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut left = budget;
    let mut picked = Vec::new();
    for (_, _, passage) in scored {
        let size = passage.chars().count();
        if size > left {
            continue;
        }
        left -= size;
        picked.push(passage);
    }
    picked
}
