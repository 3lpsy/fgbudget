/// Why a rule cannot be kept or applied. Nothing of a message is repeated.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RuleError {
    #[error("a rule has 1 to 10 conditions")]
    Conditions,
    #[error("a condition's value is 1 to 200 characters without control characters")]
    Value,
    #[error("the pattern does not compile within the size limit")]
    Pattern,
    #[error("the stored rule is not valid JSON")]
    Stored,
}
