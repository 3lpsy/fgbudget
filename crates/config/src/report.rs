use std::collections::BTreeMap;
use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;

use crate::secrets::is_secret_name;
use crate::shape::{Bounds, Kind, Shape};

/// Where a setting's value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Default,
    File,
    Env,
    Saved,
    Flag,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::File => "file",
            Self::Env => "env",
            Self::Saved => "saved",
            Self::Flag => "flag",
        }
    }
}

/// How a setting's value reads in the report. Every type a setting is parsed into has one.
pub(crate) trait Shown {
    fn shown(&self) -> String;

    /// What an editor offers for the type. Anything that is not a switch or a number is text.
    fn kind() -> Kind
    where
        Self: Sized,
    {
        Kind::Text
    }
}

macro_rules! shown_as_display {
    ($shape:expr; $($kind:ty),*) => {
        $(impl Shown for $kind {
            fn shown(&self) -> String {
                self.to_string()
            }

            fn kind() -> Kind {
                $shape
            }
        })*
    };
}

shown_as_display!(Kind::Text; String, SocketAddr);
shown_as_display!(Kind::Switch; bool);
shown_as_display!(Kind::Integer; u8, u16, u32, u64, usize, i32, i64);
shown_as_display!(Kind::Decimal; f64);

impl Shown for PathBuf {
    fn shown(&self) -> String {
        self.display().to_string()
    }
}

const UNSET: &str = "(unset)";
const REDACTED: &str = "<redacted>";
const UNREAD: &str = "(set, but not read: its feature is off)";
const RETIRED: &str = "(set, but retired: it does nothing)";
const MAX_SHOWN_CHARS: usize = 512;

/// One resolved setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportLine {
    /// The setting's variable, or its key for the few that have none.
    pub key: String,
    /// The value in effect; `<redacted>` for anything that is or leads to a credential.
    pub value: String,
    pub source: Source,
}

/// The effective configuration: every setting that was resolved, by name, with its source.
/// It never holds a secret, or the path of a file that holds one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    lines: BTreeMap<String, (String, Source)>,
    full: BTreeMap<String, String>,
    shapes: BTreeMap<String, Shape>,
}

impl Report {
    pub(crate) fn record(&mut self, key: &str, value: Option<&dyn Shown>, source: Source) {
        self.full.insert(
            key.to_owned(),
            match value {
                None => UNSET.to_owned(),
                Some(_) if is_secret_name(key) => REDACTED.to_owned(),
                Some(value) => value.shown(),
            },
        );
        let value = match value {
            None => UNSET.to_owned(),
            Some(_) if is_secret_name(key) => REDACTED.to_owned(),
            // One line a setting: a control character would break the line or the terminal.
            Some(value) => value
                .shown()
                .chars()
                .take(MAX_SHOWN_CHARS)
                .map(|c| if c.is_control() { '?' } else { c })
                .collect(),
        };
        self.lines.insert(key.to_owned(), (value, source));
    }

    /// Remembers what a setting's type is, where it is parsed.
    pub(crate) fn record_kind(&mut self, key: &str, kind: Kind) {
        self.shapes.entry(key.to_owned()).or_default().kind = kind;
    }

    /// Remembers the range a number setting is held to.
    pub(crate) fn record_bounds(&mut self, key: &str, bounds: Bounds) {
        self.shapes.entry(key.to_owned()).or_default().bounds = Some(bounds);
    }

    /// A setting's kind and range, for one that was parsed.
    pub(crate) fn shape(&self, key: &str) -> Option<&Shape> {
        self.shapes.get(key)
    }

    /// Lists a variable that is set while nothing read it, so a switch left off is noticed.
    pub(crate) fn record_unread(&mut self, key: &str, source: Source, value: &str) {
        if !self.lines.contains_key(key) {
            self.full.insert(
                key.to_owned(),
                if is_secret_name(key) {
                    REDACTED.into()
                } else {
                    value.to_owned()
                },
            );
            self.lines
                .insert(key.to_owned(), (UNREAD.to_owned(), source));
        }
    }

    /// Lists a retired setting that is set. Its value is never shown: it does nothing.
    pub(crate) fn record_retired(&mut self, key: &str, source: Source) {
        self.lines
            .insert(key.to_owned(), (RETIRED.to_owned(), source));
    }

    pub(crate) fn record_inactive(&mut self, key: &str, value: &str) {
        if !self.lines.contains_key(key) {
            self.record(key, Some(&value.to_owned()), Source::File);
        }
    }

    pub(crate) fn settings_lines(&self) -> Vec<ReportLine> {
        self.lines()
            .into_iter()
            .map(|mut line| {
                if let Some(value) = self.full.get(&line.key) {
                    line.value = value.clone();
                }
                line
            })
            .collect()
    }

    /// Every line, sorted by key.
    pub fn lines(&self) -> Vec<ReportLine> {
        let line = |(key, (value, source)): (&String, &(String, Source))| ReportLine {
            key: key.clone(),
            value: value.clone(),
            source: *source,
        };
        self.lines.iter().map(line).collect()
    }
}

impl fmt::Display for Report {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (key, (value, source)) in &self.lines {
            writeln!(formatter, "{key} = {value}  ({})", source.as_str())?;
        }
        Ok(())
    }
}
