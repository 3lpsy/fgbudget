/// What a setting's value is, so an editor offers a switch or a number field without guessing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Kind {
    Switch,
    Integer,
    Decimal,
    #[default]
    Text,
}

/// The inclusive range a number setting must lie in, as its type prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bounds {
    pub low: String,
    pub high: String,
}

/// A setting's kind and range, recorded where the setting is parsed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shape {
    pub kind: Kind,
    pub bounds: Option<Bounds>,
}

/// What a number setting counts. Every setting names its unit as the end of its variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Seconds,
    Milliseconds,
    Days,
    Months,
    Percent,
    Bytes,
    Mebibytes,
    Characters,
}

const SUFFIXES: [(&str, Unit); 9] = [
    ("_SECS", Unit::Seconds),
    ("_MS", Unit::Milliseconds),
    ("_DAYS", Unit::Days),
    ("_MONTHS", Unit::Months),
    ("_PERCENT", Unit::Percent),
    ("_CONFIDENCE", Unit::Percent),
    ("_BYTES", Unit::Bytes),
    ("_MIB", Unit::Mebibytes),
    ("_CHARS", Unit::Characters),
];

impl Unit {
    /// The unit a number setting's variable ends in. Anything that is not a number has none.
    pub(crate) fn of(key: &str, kind: Kind) -> Option<Self> {
        if !matches!(kind, Kind::Integer | Kind::Decimal) {
            return None;
        }
        SUFFIXES
            .iter()
            .find(|(suffix, _)| key.ends_with(suffix))
            .map(|(_, unit)| *unit)
    }
}
