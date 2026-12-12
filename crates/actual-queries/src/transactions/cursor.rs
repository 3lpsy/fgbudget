use std::fmt;
use std::str::FromStr;

use crate::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("cursor is not one this server handed out")]
pub struct InvalidCursor;

/// Where a page ended: the sort key of its last transaction. A transaction added or removed
/// elsewhere in the list does not shift the next page, as an offset would.
#[derive(Debug, Clone, PartialEq)]
pub struct Cursor {
    pub date: Date,
    pub starting_balance_flag: bool,
    pub sort_order: f64,
    pub id: String,
}

// The text form is `YYYYMMDD~flag~sort_order~id`: the id last, since only it is free text.
impl fmt::Display for Cursor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let flag = u8::from(self.starting_balance_flag);
        let date = self.date.to_yyyymmdd();
        write!(f, "{date}~{flag}~{}~{}", self.sort_order, self.id)
    }
}

impl FromStr for Cursor {
    type Err = InvalidCursor;

    fn from_str(text: &str) -> Result<Self, InvalidCursor> {
        let mut parts = text.splitn(4, '~');
        let (Some(date), Some(flag), Some(sort_order), Some(id)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(InvalidCursor);
        };
        let date = date.parse::<i64>().map_err(|_| InvalidCursor)?;
        let sort_order = sort_order.parse::<f64>().map_err(|_| InvalidCursor)?;
        if !sort_order.is_finite() || !super::filter::is_id(id) {
            return Err(InvalidCursor);
        }
        Ok(Self {
            date: Date::from_yyyymmdd(date).map_err(|_| InvalidCursor)?,
            starting_balance_flag: match flag {
                "0" => false,
                "1" => true,
                _ => return Err(InvalidCursor),
            },
            sort_order,
            id: id.to_owned(),
        })
    }
}
