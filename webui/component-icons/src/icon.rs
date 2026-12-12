/// The icon set. Each icon is one stroked path on a 24 by 24 grid, drawn by `Glyph`. The
/// same paths are the masks of `design/reference/icons.css`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Plus,
    Right,
    Left,
    Down,
    Check,
    Close,
    Budget,
    List,
    Inbox,
    Bank,
    Card,
    Dots,
    Sync,
    Spark,
    Receipt,
    Duplicate,
    Search,
    Split,
    Alert,
    Chart,
    Sliders,
    Target,
    Bolt,
    Swap,
    Backspace,
    Calendar,
    Users,
    Key,
    Trash,
    Copy,
    SignOut,
    Bell,
    Terminal,
    Tag,
    Up,
    Edit,
    /// An open envelope: received mail, apart from the budget's closed one.
    Mail,
    /// An open book: reference documents.
    Book,
}

impl Icon {
    pub(crate) fn path(self) -> &'static str {
        match self {
            Self::Plus => "M12 5v14M5 12h14",
            Self::Right => "M9 6l6 6-6 6",
            Self::Left => "M15 6l-6 6 6 6",
            Self::Down => "M6 9l6 6 6-6",
            Self::Check => "M5 12.5l4.5 4.5L19 7.5",
            Self::Close => "M6 6l12 12M18 6L6 18",
            Self::Budget => "M3 7h18v12H3zM3 7l9 7 9-7",
            Self::List => "M8 6h13M8 12h13M8 18h13M3.5 6h.01M3.5 12h.01M3.5 18h.01",
            Self::Inbox => "M3 13l3-8h12l3 8v6H3zM3 13h5l1.5 3h5L16 13h5",
            Self::Bank => "M3 10l9-6 9 6M5 10v8M9.5 10v8M14.5 10v8M19 10v8M3 20h18",
            Self::Card => "M3 6h18v12H3zM3 10h18M7 15h3",
            Self::Dots => "M5 12h.01M12 12h.01M19 12h.01",
            Self::Sync => {
                "M20 11a8 8 0 0 0-14.5-4M4 4v3.5h3.5M4 13a8 8 0 0 0 14.5 4M20 20v-3.5h-3.5"
            }
            Self::Spark => {
                "M11 3l1.9 5.6L18.5 10.5l-5.6 1.9L11 18l-1.9-5.6L3.5 10.5l5.6-1.9zM19 15.5l.8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8z"
            }
            Self::Receipt => "M6 3h12v18l-3-2-3 2-3-2-3 2zM9 8h6M9 12h6",
            Self::Duplicate => "M9 9h11v11H9zM5 15H4V4h11v1",
            Self::Search => "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4",
            Self::Split => "M4 12h6M10 12l5-6h5M10 12l5 6h5",
            Self::Alert => "M12 4l9 16H3zM12 10v4M12 17h.01",
            Self::Chart => "M4 20V10M10 20V4M16 20v-7M22 20H2",
            Self::Sliders => "M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4",
            Self::Target => {
                "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z"
            }
            Self::Bolt => "M13 3L5 13h6l-1 8 8-10h-6z",
            Self::Swap => "M4 8h14l-3-3M20 16H6l3 3",
            Self::Backspace => "M9 6h11v12H9l-5-6zM13 10l4 4M17 10l-4 4",
            Self::Calendar => "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4",
            Self::Users => {
                "M9 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM2.5 20c.5-3.5 3-5.5 6.5-5.5s6 2 6.5 5.5M16 4.5a3.5 3.5 0 0 1 0 6.5M18 14.8c2 .7 3.2 2.5 3.5 5.2"
            }
            Self::Key => "M8 14a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM11 12l9 0M17 12v3M20 12v2",
            Self::Trash => "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5",
            Self::Copy => "M9 9h11v11H9zM5 15H4V4h11v1",
            Self::SignOut => "M14 4h5v16h-5M10 8l-4 4 4 4M6 12h9",
            Self::Bell => "M6 17V11a6 6 0 0 1 12 0v6l2 2H4zM10 21h4",
            Self::Terminal => "M3 5h18v14H3zM7 10l3 2.5L7 15M12.5 15H17",
            Self::Tag => "M3 3h8l10 10-8 8L3 11zM7.5 7.5h.01",
            Self::Up => "M6 15l6-6 6 6",
            Self::Edit => "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4",
            Self::Mail => "M3 10l9-6 9 6v10H3zM3 10l9 6 9-6",
            Self::Book => {
                "M2 4h6a4 4 0 0 1 4 4v13a3 3 0 0 0-3-3H2zM22 4h-6a4 4 0 0 0-4 4v13a3 3 0 0 1 3-3h7z"
            }
        }
    }
}
