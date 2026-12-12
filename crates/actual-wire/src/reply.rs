use serde::{Deserialize, Serialize};

/// `{"status":"ok","data":...}`, the answer of most successful requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OkReply<T> {
    pub status: String,
    pub data: T,
}

impl<T> OkReply<T> {
    pub fn new(data: T) -> Self {
        Self {
            status: "ok".to_owned(),
            data,
        }
    }
}

/// `{}`, the `data` of a success with nothing to say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Empty {}
