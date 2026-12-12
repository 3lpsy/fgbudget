use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::{ApiError, ResponsableData};

/// The longest cursor a client may send back: a sort key and an id, both bounded.
pub const MAX_CURSOR_BYTES: usize = 2048;
/// The largest `size` any deployment can allow (`api.max_page_size`'s own ceiling).
pub const PAGE_SIZE_CEILING: u32 = 5000;

/// What every list that pages by cursor takes. `after` is the `next` of the page before.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CursorQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 1, message = "size is at least 1"))]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 2048, message = "after is a page's next"))]
    pub after: Option<String>,
}

/// One page of a list. `next` is the cursor of the page after it, `null` on the last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CursorPage<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
}

impl<T: ResponsableData> ResponsableData for CursorPage<T> {}

impl<T> CursorPage<T> {
    /// A list that holds nothing.
    pub fn empty() -> Self {
        Self {
            items: Vec::new(),
            next: None,
        }
    }
}

/// Where a page ended: the sort key of its last row and that row's id, which breaks ties. A
/// row added or removed elsewhere in the list does not shift the next page, as an offset would.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor {
    /// The sort key as the list's query compares it; empty for a list ordered by id alone.
    pub key: String,
    pub id: String,
}

fn refused() -> ApiError {
    ApiError::invalid("after is not a page's next")
}

impl Cursor {
    pub fn new(key: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            id: id.into(),
        }
    }

    /// A cursor of a list ordered by id alone.
    pub fn of_id(id: impl ToString) -> Self {
        Self::new(String::new(), id.to_string())
    }

    /// The text a client sends back. The key's length comes first, since both parts are free
    /// text and neither can hold a separator safely.
    pub fn encode(&self) -> String {
        format!("{}~{}{}", self.key.len(), self.key, self.id)
    }

    /// Reads a cursor a client sent. Anything this server could not have written is 400.
    pub fn decode(text: &str) -> Result<Self, ApiError> {
        if text.len() > MAX_CURSOR_BYTES {
            return Err(refused());
        }
        let (length, rest) = text.split_once('~').ok_or_else(refused)?;
        let is_number =
            !length.is_empty() && length.len() <= 4 && length.bytes().all(|b| b.is_ascii_digit());
        let length = length.parse::<usize>().ok().filter(|_| is_number);
        let length = length.ok_or_else(refused)?;
        if length >= rest.len() || !rest.is_char_boundary(length) {
            return Err(refused());
        }
        let (key, id) = rest.split_at(length);
        if rest.chars().any(char::is_control) {
            return Err(refused());
        }
        Ok(Self::new(key, id))
    }

    /// The cursor of an optional `after`, as a query carries it.
    pub fn of(after: Option<&str>) -> Result<Option<Self>, ApiError> {
        after.map(Self::decode).transpose()
    }

    /// The id as the number a list keyed by one expects.
    pub fn id_number<N: std::str::FromStr>(&self) -> Result<N, ApiError> {
        self.id.parse().map_err(|_| refused())
    }

    /// The key as the number a list sorted by one expects.
    pub fn key_number<N: std::str::FromStr>(&self) -> Result<N, ApiError> {
        self.key.parse().map_err(|_| refused())
    }
}

/// The page sizes a server allows (`api.default_page_size`, `api.max_page_size`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageLimits {
    pub default_size: u32,
    pub max_size: u32,
}

impl Default for PageLimits {
    fn default() -> Self {
        Self {
            default_size: 50,
            max_size: 500,
        }
    }
}

impl PageLimits {
    /// The size a request gets: what it asked for, or the default. A size of zero or above the
    /// maximum is refused, never clamped, so a client always knows how many rows a page holds.
    pub fn size(&self, asked: Option<u32>) -> Result<u32, ApiError> {
        let size = asked.unwrap_or(self.default_size);
        if (1..=self.max_size).contains(&size) {
            Ok(size)
        } else {
            Err(ApiError::invalid(format!("size is 1 to {}", self.max_size)))
        }
    }
}

/// Cuts `rows`, read one past `size`, down to the page and says whether more follow.
pub fn take_page<R>(rows: &mut Vec<R>, size: u32) -> bool {
    let size = usize::try_from(size).unwrap_or(usize::MAX);
    let has_more = rows.len() > size;
    rows.truncate(size);
    has_more
}

impl<T> CursorPage<T> {
    /// The page of `rows`, read one past `size`: `next` is the cursor of the last row kept
    /// when more follow.
    pub fn cut<R>(
        mut rows: Vec<R>,
        size: u32,
        cursor: impl Fn(&R) -> Cursor,
        item: impl FnMut(R) -> T,
    ) -> Self {
        let has_more = take_page(&mut rows, size);
        let next = rows
            .last()
            .filter(|_| has_more)
            .map(|row| cursor(row).encode());
        Self {
            items: rows.into_iter().map(item).collect(),
            next,
        }
    }
}
