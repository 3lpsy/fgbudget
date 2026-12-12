/// The section a server setting is listed in. Every setting has exactly one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    Banks,
    Mcp,
    Categorization,
    Assistant,
    Reference,
    Mail,
    MailAnalysis,
    Proposals,
    Recurring,
    SignIn,
    Http,
    Storage,
    Logging,
    Worker,
    /// Whatever no other section claims, so a new setting is never out of sight.
    General,
}

const VARIABLE: &str = "FGBUDGET_";

/// A name's start, its section, and whether a label drops that start as the section says it.
/// The first match wins, so the longer of two starts comes first.
const STARTS: [(&str, Group, bool); 23] = [
    ("BANK_SYNC_", Group::Banks, true),
    ("SIMPLEFIN_", Group::Banks, false),
    ("MCP_", Group::Mcp, true),
    ("CATEGORIZER_", Group::Categorization, true),
    ("INBOX_", Group::Categorization, false),
    ("ASSISTANT_", Group::Assistant, true),
    ("REFERENCE_", Group::Reference, true),
    ("MAIL_AI_", Group::MailAnalysis, true),
    ("MAIL_", Group::Mail, true),
    ("RECEIPTS_", Group::Mail, false),
    ("PROPOSALS_", Group::Proposals, true),
    ("RECURRING_", Group::Recurring, true),
    ("AUTH_", Group::SignIn, false),
    ("OPENID_", Group::SignIn, false),
    ("HTTP_", Group::Http, true),
    ("STORAGE_", Group::Storage, true),
    ("BACKUP_", Group::Storage, false),
    ("LOG_", Group::Logging, false),
    ("TRACING_", Group::Logging, false),
    ("UI_RUM_", Group::Logging, false),
    ("WORKER_", Group::Worker, true),
    ("NOTICES_", Group::Worker, false),
    ("ACTIVITY_LOG_", Group::Worker, false),
];

impl Group {
    /// The section of a setting, and its name without the variable's start and, where the
    /// section's title already says it, without the section's.
    pub(crate) fn of(key: &str) -> (Self, &str) {
        let name = key.strip_prefix(VARIABLE).unwrap_or(key);
        STARTS
            .iter()
            .find_map(|(start, group, is_dropped)| {
                let rest = name.strip_prefix(start)?;
                Some((*group, if *is_dropped { rest } else { name }))
            })
            .unwrap_or((Self::General, name))
    }

    /// The switch that turns the section's feature on, which its title shows as On or Off.
    pub(crate) fn switch(self) -> Option<&'static str> {
        Some(match self {
            Self::Banks => "FGBUDGET_BANK_SYNC_ENABLED",
            Self::Mcp => "FGBUDGET_MCP_ENABLED",
            Self::Categorization => "FGBUDGET_CATEGORIZER_ENABLED",
            Self::Assistant => "FGBUDGET_ASSISTANT_ENABLED",
            Self::Reference => "FGBUDGET_REFERENCE_ENABLED",
            Self::Mail => "FGBUDGET_MAIL_ENABLED",
            Self::MailAnalysis => "FGBUDGET_MAIL_AI_ENABLED",
            Self::Proposals => "FGBUDGET_PROPOSALS_ENABLED",
            Self::Recurring => "FGBUDGET_RECURRING_ENABLED",
            _ => return None,
        })
    }
}
