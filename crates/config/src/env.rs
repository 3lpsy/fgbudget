use std::cell::RefCell;
use std::str::FromStr;

use crate::ConfigError;
use crate::report::{Report, Shown, Source};
use crate::shape::Bounds;

/// The injected environment. An exported but blank variable counts as unset. Every setting
/// resolved through it is remembered with where its value came from, for `config check`.
pub(crate) struct Env<'a> {
    lookup: &'a dyn Fn(&str) -> Option<String>,
    resolved: RefCell<Report>,
    saved: Option<&'a std::collections::BTreeMap<String, String>>,
    saved_first: bool,
}

impl<'a> Env<'a> {
    pub(crate) fn new(lookup: &'a dyn Fn(&str) -> Option<String>) -> Self {
        Self {
            lookup,
            saved: None,
            saved_first: false,
            resolved: RefCell::default(),
        }
    }

    pub(crate) fn with_saved(
        mut self,
        saved: &'a std::collections::BTreeMap<String, String>,
    ) -> Self {
        self.saved = Some(saved);
        self
    }

    pub(crate) fn with_saved_first(mut self, saved_first: bool) -> Self {
        self.saved_first = saved_first;
        self
    }

    pub(crate) fn source(&self, key: &str) -> Source {
        if (self.lookup)(key).is_some_and(|value| !value.trim().is_empty()) {
            Source::Env
        } else {
            Source::Saved
        }
    }

    pub(crate) fn get(&self, key: &str) -> Option<String> {
        let value = (self.lookup)(key)
            .filter(|value| !value.trim().is_empty())
            .or_else(|| self.saved.and_then(|saved| saved.get(key).cloned()))?;
        let trimmed = value.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    }

    /// Remembers a setting no variable carries, such as `dev_mode` or the config file's path.
    pub(crate) fn note(&self, key: &str, value: Option<&dyn Shown>, source: Source) {
        self.resolved.borrow_mut().record(key, value, source);
    }

    /// What was resolved so far, taken out.
    pub(crate) fn into_report(self) -> Report {
        self.resolved.into_inner()
    }

    // Flag, then environment, then file. A flag shadows the variable before it is parsed.
    fn pick<T: FromStr>(
        &self,
        flag: Option<T>,
        key: &str,
        file: Option<T>,
    ) -> Result<(Option<T>, Source), ConfigError> {
        if self.saved_first
            && let Some(value) = self.saved.and_then(|saved| saved.get(key))
        {
            return value
                .parse()
                .map(|value| (Some(value), Source::Saved))
                .map_err(|_| ConfigError::about(key, format!("invalid {key}")));
        }
        if flag.is_some() {
            return Ok((flag, Source::Flag));
        }
        match self.get(key) {
            Some(value) => value
                .parse()
                .map(|value| (Some(value), self.source(key)))
                .map_err(|_| ConfigError::about(key, format!("invalid {key}"))),
            None if file.is_some() => Ok((file, Source::File)),
            None => Ok((None, Source::Default)),
        }
    }

    /// Flag, then environment, then file, for a setting that may stay unset.
    pub(crate) fn choose<T: FromStr + Shown>(
        &self,
        flag: Option<T>,
        key: &str,
        file: Option<T>,
    ) -> Result<Option<T>, ConfigError> {
        self.resolved.borrow_mut().record_kind(key, T::kind());
        let (value, source) = self.pick(flag, key, file)?;
        self.note(key, value.as_ref().map(|value| value as &dyn Shown), source);
        Ok(value)
    }

    /// Flag, then environment, then file, then the default.
    pub(crate) fn choose_or<T: FromStr + Shown>(
        &self,
        flag: Option<T>,
        key: &str,
        file: Option<T>,
        default: T,
    ) -> Result<T, ConfigError> {
        self.resolved.borrow_mut().record_kind(key, T::kind());
        let (value, source) = self.pick(flag, key, file)?;
        let value = value.unwrap_or(default);
        self.note(key, Some(&value), source);
        Ok(value)
    }

    /// Environment, then file, for a setting that has no flag.
    pub(crate) fn optional<T: FromStr + Shown>(
        &self,
        key: &str,
        file: Option<T>,
    ) -> Result<Option<T>, ConfigError> {
        self.choose(None, key, file)
    }

    /// Environment, then file, then the default.
    pub(crate) fn setting<T: FromStr + Shown>(
        &self,
        key: &str,
        file: Option<T>,
        default: T,
    ) -> Result<T, ConfigError> {
        self.choose_or(None, key, file, default)
    }

    /// A number with a flag that must lie in a range. The error names the variable and the range.
    pub(crate) fn number_or<T>(
        &self,
        flag: Option<T>,
        key: &str,
        file: Option<T>,
        default: T,
        range: std::ops::RangeInclusive<T>,
    ) -> Result<T, ConfigError>
    where
        T: FromStr + Shown + PartialOrd + std::fmt::Display,
    {
        let (low, high) = (range.start().to_string(), range.end().to_string());
        let rule = format!("{key} must be {low} to {high}");
        self.resolved
            .borrow_mut()
            .record_bounds(key, Bounds { low, high });
        let value = self.choose_or(flag, key, file, default)?;
        if range.contains(&value) {
            Ok(value)
        } else {
            Err(ConfigError::about(key, rule))
        }
    }

    /// A number setting that must lie in a range. The error names the variable and the range.
    pub(crate) fn number<T>(
        &self,
        key: &str,
        file: Option<T>,
        default: T,
        range: std::ops::RangeInclusive<T>,
    ) -> Result<T, ConfigError>
    where
        T: FromStr + Shown + PartialOrd + std::fmt::Display,
    {
        self.number_or(None, key, file, default, range)
    }
}
