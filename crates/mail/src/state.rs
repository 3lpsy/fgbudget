/// What became of a message, as stored in `state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    Pending,
    Matched,
    Created,
    Attention,
    Ignored,
}

/// Why a message waits for a person, as stored in `reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reason {
    NoMatch,
    NoAmount,
    NoAccount,
    SeveralMatches,
    ModelFailed,
    Undone,
    /// A person said the transaction it was matched to is not the one it is about.
    NotAMatch,
}

/// Who set a message aside, as stored in `ignored_by`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IgnoredBy {
    Rule,
    Person,
    Refused,
}

macro_rules! stored_names {
    ($kind:ident { $($variant:ident => $name:literal),+ $(,)? }) => {
        impl $kind {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $name),+
                }
            }

            pub fn parse(value: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|kind| kind.as_str() == value)
            }
        }
    };
}

stored_names!(State {
    Pending => "pending",
    Matched => "matched",
    Created => "created",
    Attention => "attention",
    Ignored => "ignored",
});

stored_names!(Reason {
    NoMatch => "no_match",
    NoAmount => "no_amount",
    NoAccount => "no_account",
    SeveralMatches => "several_matches",
    ModelFailed => "model_failed",
    Undone => "undone",
    NotAMatch => "not_a_match",
});

stored_names!(IgnoredBy {
    Rule => "rule",
    Person => "person",
    Refused => "refused",
});

impl State {
    /// Waiting on the pipeline or a person: a person may set it aside or have it read again.
    pub fn is_open(self) -> bool {
        matches!(self, Self::Pending | Self::Attention)
    }
}
