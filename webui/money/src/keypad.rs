use crate::style::style;

/// One key of the number pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Digit(u8),
    Point,
    Back,
}

/// The number pad's entry: what was pressed so far, always a valid unsigned amount in the
/// making. The sign belongs to the form (expense or income), not to the pad.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Keypad {
    units: String,
    /// `None` until the point is pressed.
    fraction: Option<String>,
}

/// Nine digits of units: far past any household amount, far short of overflow.
const MAX_UNITS: usize = 9;

impl Keypad {
    /// Starts from an existing amount, for an edit. The sign is dropped.
    pub fn from_minor(minor: i64) -> Self {
        let style = style();
        let (unit, magnitude) = (style.unit(), minor.unsigned_abs());
        let places = usize::from(style.places());
        let fraction = magnitude % unit;
        Self {
            units: match magnitude / unit {
                0 => String::new(),
                units => units.to_string(),
            },
            fraction: (fraction != 0).then(|| format!("{fraction:0places$}")),
        }
    }

    /// Applies a key. A key that cannot extend the amount is ignored.
    pub fn press(&mut self, key: Key) {
        let places = usize::from(style().places());
        match (key, &mut self.fraction) {
            (Key::Digit(digit), Some(fraction)) if digit < 10 && fraction.len() < places => {
                fraction.push(char::from(b'0' + digit));
            }
            (Key::Digit(digit), None) if digit < 10 && self.units.len() < MAX_UNITS => {
                // A leading zero adds nothing.
                if digit != 0 || !self.units.is_empty() {
                    self.units.push(char::from(b'0' + digit));
                }
            }
            (Key::Point, None) if places > 0 => self.fraction = Some(String::new()),
            (Key::Back, Some(fraction)) => {
                if fraction.pop().is_none() {
                    self.fraction = None;
                }
            }
            (Key::Back, None) => {
                self.units.pop();
            }
            _ => {}
        }
    }

    pub fn minor(&self) -> i64 {
        let style = style();
        let places = usize::from(style.places());
        let units: i64 = self.units.parse().unwrap_or(0);
        let fraction = self.fraction.as_deref().unwrap_or_default();
        // Fewer digits than the currency has are its leading ones.
        let fraction: i64 = format!("{fraction:0<places$}").parse().unwrap_or(0);
        units * i64::try_from(style.unit()).unwrap_or(1) + fraction
    }

    pub fn is_zero(&self) -> bool {
        self.minor() == 0
    }

    /// What the pad shows, exactly as typed: `42.5`, `0`, `7.`.
    pub fn text(&self) -> String {
        let units = if self.units.is_empty() {
            "0"
        } else {
            &self.units
        };
        match &self.fraction {
            Some(fraction) => format!("{units}{}{fraction}", style().decimal_mark()),
            None => units.to_owned(),
        }
    }
}
