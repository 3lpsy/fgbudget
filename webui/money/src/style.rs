use std::cell::RefCell;
use std::rc::Rc;

/// How the open budget writes and reads an amount: its currency mark, digits of fraction,
/// marks and grouping, and whether fractions show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Style {
    symbol: String,
    places: u8,
    group: char,
    decimal: char,
    is_indian: bool,
    hide_fraction: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self::new("comma-dot", "$", 2, false)
    }
}

impl Style {
    /// `number_format` is one of an Actual client's five, and any other reads as `comma-dot`.
    /// `places` is the currency's digits of fraction, at most four.
    pub fn new(number_format: &str, symbol: &str, places: u8, hide_fraction: bool) -> Self {
        let (group, decimal) = match number_format {
            "dot-comma" => ('.', ','),
            "space-comma" => ('\u{a0}', ','),
            "apostrophe-dot" => ('\u{2019}', '.'),
            _ => (',', '.'),
        };
        Self {
            symbol: symbol.to_owned(),
            places: places.min(4),
            group,
            decimal,
            is_indian: number_format == "comma-dot-in",
            hide_fraction,
        }
    }

    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    pub fn places(&self) -> u8 {
        self.places
    }

    /// The mark between the whole and the fraction.
    pub fn decimal_mark(&self) -> char {
        self.decimal
    }

    pub(crate) fn group_mark(&self) -> char {
        self.group
    }

    /// Whether a typed character groups digits as this style's mark does: a space for the
    /// no-break one, an apostrophe for the typographic one.
    pub(crate) fn is_group(&self, typed: char) -> bool {
        typed == self.group
            || (self.group == '\u{a0}' && matches!(typed, ' ' | '\u{202f}'))
            || (self.group == '\u{2019}' && typed == '\'')
    }

    pub(crate) fn is_indian(&self) -> bool {
        self.is_indian
    }

    pub(crate) fn is_fraction_hidden(&self) -> bool {
        self.hide_fraction
    }

    /// Minor units in one whole unit of the currency.
    pub fn unit(&self) -> u64 {
        10_u64.pow(u32::from(self.places))
    }
}

thread_local! {
    static STYLE: RefCell<Rc<Style>> = RefCell::new(Rc::new(Style::default()));
}

/// Every amount from now on is written and read this way. The app sets it from the open
/// budget's locale before it draws the budget.
pub fn set_style(style: Style) {
    STYLE.with(|current| *current.borrow_mut() = Rc::new(style));
}

/// The style amounts are written in now.
pub fn style() -> Rc<Style> {
    STYLE.with(|current| current.borrow().clone())
}

/// The currency mark written before a large figure, such as `$`.
pub fn symbol() -> String {
    style().symbol.clone()
}

/// Whether an amount has a fraction that a cell of whole units would lose.
pub fn is_fractional(minor: i64) -> bool {
    !minor.unsigned_abs().is_multiple_of(style().unit())
}
