use crate::message::address;
use crate::message::{Check, Head, PolicyError, Verdict};

const MAX_ALLOWED: usize = 50;
/// The id Amazon SES writes in its Authentication-Results header.
const SES_AUTHSERV_ID: &str = "amazonses.com";
const ALL_CHECKS: [Check; 5] = [
    Check::Spam,
    Check::Virus,
    Check::Spf,
    Check::Dkim,
    Check::Dmarc,
];

/// The addresses allowed to send receipts in. Whole addresses only: no domains, no patterns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allowlist(Vec<String>);

impl Allowlist {
    pub fn new<S: AsRef<str>>(addresses: &[S]) -> Result<Self, PolicyError> {
        if addresses.is_empty() || addresses.len() > MAX_ALLOWED {
            return Err(PolicyError::AllowlistCount(MAX_ALLOWED));
        }
        addresses
            .iter()
            .map(|entry| address::normalize(entry.as_ref()).ok_or(PolicyError::Address))
            .collect::<Result<Vec<_>, _>>()
            .map(Self)
    }

    pub fn is_allowed(&self, address: &str) -> bool {
        let address = address.trim().to_ascii_lowercase();
        self.0.contains(&address)
    }
}

/// Who may send receipts in and what the receiving server must have said about the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SenderPolicy {
    allowlist: Allowlist,
    is_verdict_required: bool,
    authserv_id: String,
}

impl SenderPolicy {
    /// Verdicts required, from Amazon SES. An address is only as good as the DMARC check
    /// behind it, so the lenient form is for a server that writes no verdicts at all.
    pub fn new(allowlist: Allowlist) -> Self {
        Self {
            allowlist,
            is_verdict_required: true,
            authserv_id: SES_AUTHSERV_ID.to_owned(),
        }
    }

    /// `false` accepts a message without verdicts; one that is present must still pass.
    pub fn with_required_verdicts(mut self, is_required: bool) -> Self {
        self.is_verdict_required = is_required;
        self
    }

    /// The receiving server's id in the Authentication-Results header it adds.
    pub fn with_authserv_id(mut self, authserv_id: &str) -> Result<Self, PolicyError> {
        let id = authserv_id.trim();
        let is_id = (1..=255).contains(&id.len()) && id.chars().all(|c| c.is_ascii_graphic());
        if !is_id || id.contains([';', '(', ')']) {
            return Err(PolicyError::AuthservId);
        }
        self.authserv_id = id.to_ascii_lowercase();
        Ok(self)
    }
}

/// Why a message was turned away. It names the check, never the message's content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Rejection {
    #[error("the message has no single From address")]
    SenderMissing,
    #[error("the From address is not in the allowlist")]
    SenderNotAllowed,
    #[error("the envelope sender is not in the allowlist")]
    EnvelopeNotAllowed,
    #[error("the receiving server recorded no {0:?} verdict")]
    VerdictMissing(Check),
    #[error("the {0:?} verdict is not a pass")]
    VerdictNotPass(Check),
}

/// Accepts a message only when its From address and its envelope sender are allowlisted and
/// every verdict the receiving server recorded is a pass. Under the default policy the spam,
/// virus and DMARC verdicts must also be there: without DMARC a From address proves nothing.
pub fn admit(head: &Head, policy: &SenderPolicy) -> Result<(), Rejection> {
    let from = head.from.as_ref().ok_or(Rejection::SenderMissing)?;
    if !policy.allowlist.is_allowed(&from.address) {
        return Err(Rejection::SenderNotAllowed);
    }
    let is_envelope_allowed = head
        .envelope_from
        .as_deref()
        .is_none_or(|envelope| policy.allowlist.is_allowed(envelope));
    if !is_envelope_allowed {
        return Err(Rejection::EnvelopeNotAllowed);
    }
    for check in ALL_CHECKS {
        let is_required = policy.is_verdict_required
            && matches!(check, Check::Spam | Check::Virus | Check::Dmarc);
        match head.verdicts.of(check, &policy.authserv_id) {
            Some(Verdict::Pass) => {}
            Some(_) => return Err(Rejection::VerdictNotPass(check)),
            None if is_required => return Err(Rejection::VerdictMissing(check)),
            None => {}
        }
    }
    Ok(())
}
