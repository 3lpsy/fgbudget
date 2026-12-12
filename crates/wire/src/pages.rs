//! The queries of the lists that page by cursor: `size`, `after` and what narrows each list.
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::validate::validate_search;
use crate::{LogLevel, LogOrder, NoticeSeverity, ProposalState};

/// A page of a budget's list that nothing narrows: `?budget=&size=&after=`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScopedPageQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 1, message = "size is at least 1"))]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 2048, message = "after is a page's next"))]
    pub after: Option<String>,
}

/// `GET /payees/page` and `GET /rules/page`: a page, narrowed by a text to find.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchPageQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    /// Looked for without regard to case; blank narrows nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[validate(custom(function = "validate_search"))]
    pub search: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 1, message = "size is at least 1"))]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 2048, message = "after is a page's next"))]
    pub after: Option<String>,
}

impl SearchPageQuery {
    /// The text to find, or none when it is blank.
    pub fn wanted(&self) -> Option<&str> {
        Some(self.search.trim()).filter(|text| !text.is_empty())
    }
}

/// What an inbox item asks, as `?kind=` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InboxKindName {
    Categorize,
    Receipt,
    Duplicate,
}

/// `GET /inbox/page`: a page of the waiting items, of one kind when `kind` is given.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InboxPageQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<InboxKindName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 1, message = "size is at least 1"))]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 2048, message = "after is a page's next"))]
    pub after: Option<String>,
}

/// `GET /notices/page`: a page of the feed and what narrows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoticePageQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<NoticeSeverity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 32, message = "Source must be 1 to 32 characters"))]
    pub source: Option<String>,
    /// Only the notices nobody has read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unread: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 1, message = "size is at least 1"))]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 2048, message = "after is a page's next"))]
    pub after: Option<String>,
}

/// `GET /logs/page`: a page of the recent log and what narrows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogPageQuery {
    /// The least level wanted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<LogLevel>,
    /// Only records whose target starts with this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 128, message = "Target must be 1 to 128 characters"))]
    pub target: Option<String>,
    /// Looked for in the message and the fields, ignoring case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 128, message = "Text must be 1 to 128 characters"))]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 64, message = "Request id must be 1 to 64 characters"))]
    pub request_id: Option<String>,
    /// Only records at or after this time, in Unix milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 0, message = "Since must not be negative"))]
    pub since: Option<i64>,
    /// Only records at or before this time, in Unix milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 0, message = "Until must not be negative"))]
    pub until: Option<i64>,
    /// Which end the pages start from; a cursor reads on in the order it was given in.
    #[serde(default)]
    pub order: LogOrder,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 1, message = "size is at least 1"))]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 2048, message = "after is a page's next"))]
    pub after: Option<String>,
}

/// `GET /proposals/page`: a page of a budget's proposals, in one state when `state` is given.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposalPageQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ProposalState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 1, message = "size is at least 1"))]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 2048, message = "after is a page's next"))]
    pub after: Option<String>,
}

/// `GET /activity/page`: a page of what features did to a budget, of one action code and one
/// user's when those are given.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActivityPageQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 64, message = "action is an action code"))]
    pub action: Option<String>,
    /// A user id, not a display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 128, message = "user is a user id"))]
    pub user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 1, message = "size is at least 1"))]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 2048, message = "after is a page's next"))]
    pub after: Option<String>,
}

/// `GET /recurring/items/page`: a page of a budget's recurring items, in one status when
/// `status` is given and whose name or payee holds `search` when it is not blank.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecurringPageQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<crate::RecurringStatus>,
    /// Looked for without regard to case; blank narrows nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[validate(custom(function = "validate_search"))]
    pub search: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 1, message = "size is at least 1"))]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 2048, message = "after is a page's next"))]
    pub after: Option<String>,
}

/// `GET /recurring/upcoming`: what falls due in the next `days`, 30 when not given.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecurringUpcomingQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 1, max = 90, message = "days is 1 to 90"))]
    pub days: Option<u32>,
}

impl RecurringPageQuery {
    /// The text to find, or none when it is blank.
    pub fn wanted(&self) -> Option<&str> {
        Some(self.search.trim()).filter(|text| !text.is_empty())
    }
}
