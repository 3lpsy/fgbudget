use serde::Deserialize;

use super::{Account, Connection};

/// The answer of `/accounts`, in the shape of protocol version 1 or 2: each version's own
/// fields are empty when the server speaks the other.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AccountSet {
    /// Version 1 (deprecated in 2): messages for the user. Read them through `notices`.
    #[serde(default)]
    pub errors: Vec<String>,
    /// Version 2: structured errors. Read them through `notices`.
    #[serde(default)]
    pub errlist: Vec<ServerError>,
    #[serde(default)]
    pub connections: Vec<Connection>,
    pub accounts: Vec<Account>,
}

/// One entry of version 2's `errlist`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ServerError {
    /// `gen.`, `con.` or `act.` plus an optional subcode, such as `con.auth`.
    pub code: String,
    /// Left out by a sloppy server, it is empty: the code still says what happened.
    #[serde(default)]
    pub msg: String,
    #[serde(default)]
    pub conn_id: Option<String>,
    #[serde(default)]
    pub account_id: Option<String>,
}

/// The longest code a log line keeps: anything longer is not a code.
const MAX_CODE_BYTES: usize = 32;

/// Short machine text, such as `con.auth`: never a message, which can quote a bank's words.
fn is_code(code: &str) -> bool {
    (1..=MAX_CODE_BYTES).contains(&code.len())
        && code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte))
}

impl AccountSet {
    /// The code of the first structured error, such as `con.auth`, for a log line.
    pub fn first_code(&self) -> Option<&str> {
        self.errlist.first().map(|error| error.code.as_str())
    }

    /// Every distinct code of the structured errors, in their order, for a log line. A code
    /// that is not short machine text is left out.
    pub fn codes(&self) -> Vec<&str> {
        let mut codes: Vec<&str> = Vec::new();
        for code in self.errlist.iter().map(|error| error.code.as_str()) {
            if is_code(code) && !codes.contains(&code) {
                codes.push(code);
            }
        }
        codes
    }
}
