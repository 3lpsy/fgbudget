use super::{AccountSet, ServerError};

const MAX_MESSAGE_CHARS: usize = 500;

/// What a server message is about, from the prefix of its code. An unknown subcode falls back
/// to its prefix, as the protocol asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeScope {
    General,
    Connection,
    Account,
}

/// A message from the server meant for the user, such as a connection that needs signing in
/// again. It is data, not a failure: the same answer still carries the accounts that worked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub scope: NoticeScope,
    /// Version 2's code, such as `con.auth`. Version 1 has none.
    pub code: Option<String>,
    /// Cleaned for display: no control character, at most 500 characters.
    pub message: String,
    pub conn_id: Option<String>,
    pub account_id: Option<String>,
}

impl Notice {
    /// The server or one connection wants the user to authenticate again.
    pub fn is_auth(&self) -> bool {
        matches!(self.code.as_deref(), Some("gen.auth" | "con.auth"))
    }

    /// `gen.api`: the client misused the API. For the developer's log, not for a person.
    pub fn is_for_developers(&self) -> bool {
        self.code.as_deref() == Some("gen.api")
    }

    /// The data of one account is missing or incomplete for now; the next fetch may have it.
    pub fn is_retry_later(&self) -> bool {
        matches!(self.code.as_deref(), Some("act.failed" | "act.missingdata"))
    }

    fn from_error(error: &ServerError) -> Self {
        let scope = match error.code.split('.').next() {
            Some("con") => NoticeScope::Connection,
            Some("act") => NoticeScope::Account,
            _ => NoticeScope::General,
        };
        Self {
            scope,
            code: Some(clean(&error.code)),
            message: clean(&error.msg),
            conn_id: error.conn_id.clone(),
            account_id: error.account_id.clone(),
        }
    }
}

impl AccountSet {
    /// Every message of the answer, structured ones first, each message once.
    pub fn notices(&self) -> Vec<Notice> {
        let mut notices: Vec<Notice> = self.errlist.iter().map(Notice::from_error).collect();
        for message in &self.errors {
            let message = clean(message);
            if !notices.iter().any(|notice| notice.message == message) {
                notices.push(Notice {
                    scope: NoticeScope::General,
                    code: None,
                    message,
                    conn_id: None,
                    account_id: None,
                });
            }
        }
        notices
    }
}

// The protocol requires sanitizing server messages before a user sees them.
fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(MAX_MESSAGE_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}
