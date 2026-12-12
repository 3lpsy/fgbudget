/// How a text argument is written, beyond its length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Any text but control characters; line breaks and tabs are text.
    Plain,
    /// A row id: no control character.
    Id,
    /// `YYYY-MM-DD`.
    Date,
    /// `YYYY-MM`.
    Month,
}

/// What one argument holds: the subset of JSON Schema the tools need, read the same way when
/// it is rendered for a client and when a call's arguments are checked.
#[derive(Debug, Clone, Copy)]
pub enum Value {
    Text {
        min: usize,
        max: usize,
        format: Format,
    },
    /// One of these words.
    Choice(&'static [&'static str]),
    Integer {
        min: i64,
        max: i64,
    },
    Boolean,
    List {
        item: &'static Value,
        min: usize,
        max: usize,
    },
    Object(&'static [Prop]),
    Wire {
        schema: fn() -> serde_json::Value,
        accepts: fn(&serde_json::Value) -> bool,
    },
}

/// One named field of an object.
#[derive(Debug, Clone, Copy)]
pub struct Prop {
    pub name: &'static str,
    pub description: &'static str,
    pub value: Value,
    pub required: bool,
    /// `null` is accepted as well as the value.
    pub nullable: bool,
}

impl Prop {
    pub const fn required(name: &'static str, description: &'static str, value: Value) -> Self {
        Self {
            name,
            description,
            value,
            required: true,
            nullable: false,
        }
    }

    pub const fn optional(name: &'static str, description: &'static str, value: Value) -> Self {
        Self {
            name,
            description,
            value,
            required: false,
            nullable: false,
        }
    }

    /// Sent every time, and may be `null`.
    pub const fn nullable(name: &'static str, description: &'static str, value: Value) -> Self {
        Self {
            name,
            description,
            value,
            required: true,
            nullable: true,
        }
    }

    /// May be left out or sent as `null`.
    pub const fn maybe(name: &'static str, description: &'static str, value: Value) -> Self {
        Self {
            name,
            description,
            value,
            required: false,
            nullable: true,
        }
    }
}

/// A row id, as the API takes one.
pub const ID: Value = Value::Text {
    min: 1,
    max: 128,
    format: Format::Id,
};
pub const DATE: Value = Value::Text {
    min: 10,
    max: 10,
    format: Format::Date,
};
pub const MONTH: Value = Value::Text {
    min: 7,
    max: 7,
    format: Format::Month,
};

/// Plain text of at most `max` characters, possibly empty.
pub const fn text(max: usize) -> Value {
    Value::Text {
        min: 0,
        max,
        format: Format::Plain,
    }
}

/// Plain text of 1 to `max` characters.
pub const fn words(max: usize) -> Value {
    Value::Text {
        min: 1,
        max,
        format: Format::Plain,
    }
}
