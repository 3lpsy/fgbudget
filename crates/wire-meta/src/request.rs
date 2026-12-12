use serde::{Deserialize, Serialize};

/// The request body envelope. A body without `data` does not parse, so no route sees a half request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestData<T> {
    pub data: T,
}

impl<T> RequestData<T> {
    pub fn new(data: T) -> Self {
        Self { data }
    }
}
