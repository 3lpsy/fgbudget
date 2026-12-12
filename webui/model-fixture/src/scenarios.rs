//! Named fixture scenarios selected by `?as=<scenario>` in previews and screenshot captures.
use crate::backend::FixtureBackend;

/// Every scenario name recognized by `FixtureBackend::named`.
pub const SCENARIOS: &[&str] = &[
    "default",
    "signed-out",
    "unreachable",
    "error",
    "empty",
    "newcomer",
    "newcomer-reader",
    "reader",
    "member",
    "basic",
    "payments",
    "large",
    "abroad",
    "failing",
    "bridge-spent",
];

impl FixtureBackend {
    /// Builds the named fixture scenario; unknown names fall back to `default`.
    pub fn named(name: &str) -> Self {
        match name {
            "signed-out" => Self::signed_out(),
            "unreachable" => Self::unreachable(),
            "error" => Self::data_error(),
            "empty" => Self::empty(),
            "reader" => Self::read_only(),
            "member" => Self::member(),
            "newcomer" => Self::without_budget(),
            "newcomer-reader" => Self::without_budget_read_only(),
            "basic" => Self::without_features(),
            "payments" => Self::with_payment_review(),
            "large" => Self::large(),
            "abroad" => Self::abroad(),
            "failing" => Self::failing(),
            "bridge-spent" => Self::bridge_spent(),
            _ => Self::default(),
        }
    }
}
