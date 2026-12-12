/// A category that is computed, never stored: it has no row in `categories`, no budgeted
/// amount and no balance, and an Actual client never sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PseudoCategory {
    /// What the client's "uncategorized" page lists, as a category of its own.
    Uncategorized,
}

impl PseudoCategory {
    pub const ALL: [Self; 1] = [Self::Uncategorized];

    /// The id answers carry. The prefix keeps it apart from every id a client writes.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Uncategorized => "fgbudget:uncategorized",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Uncategorized => "Uncategorized",
        }
    }

    /// The folded names no stored category or group may take, both spellings.
    const fn reserved(self) -> &'static [&'static str] {
        match self {
            Self::Uncategorized => &["uncategorized", "uncategorised"],
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|pseudo| pseudo.id() == id)
    }

    /// The pseudo category a stored name would be mistaken for, case and surrounding
    /// whitespace aside.
    pub fn named(name: &str) -> Option<Self> {
        let folded = name.trim().to_lowercase();
        Self::ALL
            .into_iter()
            .find(|pseudo| pseudo.reserved().contains(&folded.as_str()))
    }
}

/// Whether a category or group of this name would read as a pseudo category.
pub fn is_reserved_name(name: &str) -> bool {
    PseudoCategory::named(name).is_some()
}

/// Whether a stored category or group may be given `name`. `current` is the name it has:
/// keeping it is allowed, since an Actual client may have written it; any other reserved
/// spelling, a change of case included, is not.
pub fn is_free_name(name: &str, current: Option<&str>) -> bool {
    !is_reserved_name(name) || current == Some(name)
}
