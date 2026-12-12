use std::time::Duration;

/// What a requested run would do right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunRequest {
    Started,
    /// A run of the file is in flight and does the same work.
    Running,
    /// Every connection was asked within the manual gap or used its day of requests to the
    /// bridge; one may be asked again after this.
    Waiting(Duration),
}
