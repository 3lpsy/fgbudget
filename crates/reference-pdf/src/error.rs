#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("This PDF is invalid, encrypted, or exceeds the extraction limits")]
    Invalid,
    #[error("This PDF has no selectable text")]
    NoText,
    #[error("The PDF exceeds the text or page limit")]
    TooLarge,
    #[error("Another PDF is being read. Try again shortly")]
    Busy,
    #[error("PDF extraction is unavailable on this server")]
    Unavailable,
}
