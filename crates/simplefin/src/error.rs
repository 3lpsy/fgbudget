/// Why a value was refused before any request was made. No variant repeats the value: a token
/// or an access URL is a credential.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InputError {
    #[error("the setup token is not base64")]
    TokenNotBase64,
    #[error("the setup token does not hold a URL")]
    TokenNotAUrl,
    #[error("the access URL is not a URL")]
    NotAUrl,
    #[error("SimpleFIN URLs must use https")]
    NotHttps,
    #[error("the access URL carries no user name and password")]
    MissingCredentials,
    #[error("the access URL's credentials are not valid percent-encoded text")]
    CredentialEncoding,
    #[error("a claim URL must not carry a user name or a password")]
    UnexpectedCredentials,
    #[error("the access URL must not carry a query or a fragment")]
    QueryOrFragment,
    #[error("a date range must start at or after the epoch and end after it starts")]
    DateRange,
    #[error("the date range needs {needed} requests; at most {max} are allowed")]
    RangeTooLong { needed: u64, max: u32 },
    #[error("an account id must be 1 to 256 characters with no control character")]
    AccountId,
    #[error("too many account filters; at most {0} are allowed")]
    TooManyAccounts(usize),
    #[error("invalid limit: {0}")]
    Limit(&'static str),
}

/// Why a request failed. No variant carries a URL, a credential or the answer's text; a
/// refused redirect names its host alone.
#[derive(Debug, thiserror::Error)]
pub enum SimplefinError {
    #[error(transparent)]
    Input(#[from] InputError),
    /// 403 on claim: the token is unknown or already claimed. The user should disable it, since
    /// someone else may hold the access URL.
    #[error("the setup token was refused; it may already have been claimed by someone else")]
    ClaimRefused,
    #[error("the server's access URL was not usable: {0}")]
    BadAccessUrl(InputError),
    /// 403 on `/accounts`: access was revoked or the credentials are wrong.
    #[error("SimpleFIN refused the access URL; access may have been revoked")]
    AccessRefused,
    #[error("SimpleFIN requires payment for this access")]
    PaymentRequired,
    #[error("SimpleFIN answered {0}")]
    Status(u16),
    /// A redirect to a host that may not have the credential. The request was not repeated.
    #[error("The bank bridge sent us to another address ({0}). Nothing was sent there.")]
    RedirectElsewhere(String),
    #[error("The bank bridge sent us to another address that could not be read.")]
    RedirectUnreadable,
    #[error("The bank bridge kept sending us to another address.")]
    TooManyRedirects,
    #[error("SimpleFIN did not answer in time")]
    Timeout,
    #[error("SimpleFIN could not be reached: {0}")]
    Transport(String),
    #[error("SimpleFIN's answer was larger than {0} bytes")]
    TooLarge(usize),
    /// Where the answer stopped being readable. Never its text: an answer is bank data.
    #[error("SimpleFIN's answer could not be read at line {line}, column {column}")]
    Decode { line: usize, column: usize },
}

/// Why a decimal string is not an exact amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AmountError {
    #[error("the amount is not a decimal number")]
    Malformed,
    #[error("the amount does not fit")]
    Overflow,
    #[error("the amount has more decimal places than the currency's minor unit")]
    TooPrecise,
}

/// Why a transaction could not become a `BankTransaction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MappingError {
    #[error("the transaction has no id")]
    NoId,
    #[error("the transaction has no usable date")]
    NoDate,
    #[error(transparent)]
    Amount(#[from] AmountError),
}
