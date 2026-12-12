/// What a backend call answers: its value, or why it failed.
pub(crate) type Outcome<T = ()> = Result<T, crate::BackendError>;
