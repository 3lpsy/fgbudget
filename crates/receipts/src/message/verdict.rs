use fgbudget_categorizer::clean;

const MAX_AUTH_HEADERS: usize = 8;
const MAX_AUTHSERV_CHARS: usize = 255;

/// What the receiving server concluded about one check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail,
    /// Any other word: `GRAY`, `PROCESSING_FAILED`, `none`, `neutral`, `softfail`.
    Other,
    /// Stated more than once with different results, so neither can be believed.
    Conflicting,
}

/// The checks a receiving server reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Spam,
    Virus,
    Spf,
    Dkim,
    Dmarc,
}

/// One Authentication-Results header: who vouches, and for what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthResults {
    /// Lower-cased. Only the receiving server's own id is worth believing.
    pub authserv_id: String,
    pub spf: Option<Verdict>,
    pub dkim: Option<Verdict>,
    pub dmarc: Option<Verdict>,
}

/// Every verdict a message carries, as written. A sender can write these headers too: a scan
/// stated twice differently conflicts, and sender checks come only from the topmost
/// Authentication-Results of the configured server, which sits above anything a sender wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Verdicts {
    /// The `X-SES-Spam-Verdict` and `X-SES-Virus-Verdict` headers.
    pub spam: Option<Verdict>,
    pub virus: Option<Verdict>,
    /// Authentication-Results headers, topmost (most recently added) first.
    pub authentication: Vec<AuthResults>,
}

impl Verdicts {
    /// The verdict for one check. SPF, DKIM and DMARC are read only from the topmost
    /// Authentication-Results of `authserv_id`: no other header can vouch for a sender.
    pub fn of(&self, check: Check, authserv_id: &str) -> Option<Verdict> {
        let trusted = || {
            self.authentication
                .iter()
                .find(|results| results.authserv_id.eq_ignore_ascii_case(authserv_id))
        };
        match check {
            Check::Spam => self.spam,
            Check::Virus => self.virus,
            Check::Spf => trusted().and_then(|results| results.spf),
            Check::Dkim => trusted().and_then(|results| results.dkim),
            Check::Dmarc => trusted().and_then(|results| results.dmarc),
        }
    }
}

/// Reads the verdict headers of a message, given as (name, raw value) in header order.
pub(crate) fn read<'a>(headers: impl Iterator<Item = (&'a str, &'a str)>) -> Verdicts {
    let mut verdicts = Verdicts::default();
    for (name, value) in headers {
        let slot = match name.to_ascii_lowercase().as_str() {
            "x-ses-spam-verdict" => &mut verdicts.spam,
            "x-ses-virus-verdict" => &mut verdicts.virus,
            "authentication-results" => {
                if verdicts.authentication.len() < MAX_AUTH_HEADERS {
                    verdicts.authentication.push(auth_results(value));
                }
                continue;
            }
            _ => continue,
        };
        record(slot, word(value));
    }
    verdicts
}

fn word(value: &str) -> Verdict {
    let value = value.trim();
    if value.eq_ignore_ascii_case("pass") {
        Verdict::Pass
    } else if value.eq_ignore_ascii_case("fail") {
        Verdict::Fail
    } else {
        Verdict::Other
    }
}

// A check stated twice is believed only when both say the same.
fn record(slot: &mut Option<Verdict>, verdict: Verdict) {
    *slot = match *slot {
        Some(earlier) if earlier != verdict => Some(Verdict::Conflicting),
        _ => Some(verdict),
    };
}

// `id; spf=pass (comment) smtp.mailfrom=...; dkim=pass header.i=...; dmarc=pass ...`
fn auth_results(value: &str) -> AuthResults {
    let plain = without_comments(value);
    let mut sections = plain.split(';');
    let id = sections
        .next()
        .and_then(|section| section.split_whitespace().next())
        .unwrap_or("");
    let mut results = AuthResults {
        authserv_id: clean(&id.to_ascii_lowercase(), MAX_AUTHSERV_CHARS),
        spf: None,
        dkim: None,
        dmarc: None,
    };
    for section in sections {
        let Some((method, result)) = section
            .split_whitespace()
            .next()
            .and_then(|first| first.split_once('='))
        else {
            continue;
        };
        let verdict = word(result);
        match method.to_ascii_lowercase().as_str() {
            "spf" => record(&mut results.spf, verdict),
            "dmarc" => record(&mut results.dmarc, verdict),
            // A message may carry several signatures; one that verifies is enough.
            "dkim" if results.dkim != Some(Verdict::Pass) => results.dkim = Some(verdict),
            _ => {}
        }
    }
    results
}

// Comments may hold `;` and `=`, which would read as results.
fn without_comments(value: &str) -> String {
    let mut depth = 0_u32;
    let mut plain = String::new();
    for c in value.chars() {
        match c {
            '(' => depth = depth.saturating_add(1),
            ')' => depth = depth.saturating_sub(1),
            c if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    plain
}
