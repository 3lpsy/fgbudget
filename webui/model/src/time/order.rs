use std::cell::Cell;

use super::{Date, InvalidDate};

thread_local! {
    static FORMAT: Cell<&'static str> = const { Cell::new("MM/dd/yyyy") };
}

pub fn set_date_format(date_format: &str) {
    let pattern = match date_format {
        "dd/MM/yyyy" => "dd/MM/yyyy",
        "yyyy-MM-dd" => "yyyy-MM-dd",
        "MM.dd.yyyy" => "MM.dd.yyyy",
        "dd.MM.yyyy" => "dd.MM.yyyy",
        "dd-MM-yyyy" => "dd-MM-yyyy",
        _ => "MM/dd/yyyy",
    };
    FORMAT.set(pattern);
}

pub fn date_format() -> &'static str {
    FORMAT.get()
}

pub(super) fn is_day_first() -> bool {
    date_format().starts_with("dd")
}

impl Date {
    pub fn for_input(self) -> String {
        date_format()
            .replace("yyyy", &format!("{:04}", self.month().year()))
            .replace("MM", &format!("{:02}", self.month().month()))
            .replace("dd", &format!("{:02}", self.day()))
    }

    pub fn from_input(text: &str) -> Result<Self, InvalidDate> {
        Self::from_pattern(text, date_format())
    }

    /// A day written in `pattern`, one of the date formats a budget can choose.
    pub fn from_pattern(text: &str, pattern: &str) -> Result<Self, InvalidDate> {
        if pattern == "yyyy-MM-dd" {
            return text.parse();
        }
        let sep = char::from(*pattern.as_bytes().get(2).ok_or(InvalidDate)?);
        let (first, tail) = text.split_once(sep).ok_or(InvalidDate)?;
        let (second, year) = tail.split_once(sep).ok_or(InvalidDate)?;
        let (month, day) = if pattern.starts_with("dd") {
            (second, first)
        } else {
            (first, second)
        };
        format!("{year}-{month:0>2}-{day:0>2}").parse()
    }
}
