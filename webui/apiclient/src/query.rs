use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

/// Everything but letters, digits and the four marks no URL part gives a meaning to.
const SAFE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

/// One path segment, escaped so an id can never name another route.
pub(crate) fn segment(value: &str) -> String {
    utf8_percent_encode(value, SAFE).to_string()
}

/// A path and its query, built pair by pair.
pub(crate) struct Query {
    path: String,
    pairs: Vec<String>,
    pub is_long: bool,
}

impl Query {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            pairs: Vec::new(),
            is_long: false,
        }
    }

    /// Provider and model calls receive the longer response deadline.
    pub fn long(mut self) -> Self {
        self.is_long = true;
        self
    }

    pub fn with(mut self, key: &str, value: impl AsRef<str>) -> Self {
        self.pairs
            .push(format!("{key}={}", segment(value.as_ref())));
        self
    }

    /// Adds the pair only when there is a value.
    pub fn with_some(self, key: &str, value: Option<impl AsRef<str>>) -> Self {
        match value {
            Some(value) => self.with(key, value),
            None => self,
        }
    }

    pub fn finish(self) -> String {
        if self.pairs.is_empty() {
            self.path
        } else {
            format!("{}?{}", self.path, self.pairs.join("&"))
        }
    }
}
