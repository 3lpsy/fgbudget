//! The stable action codes of the activity log. A reader may filter by them, so a code
//! never changes its meaning.

pub const PROPOSAL_CREATED: &str = "proposal.created";
pub const PROPOSAL_APPLIED: &str = "proposal.applied";
pub const PROPOSAL_REJECTED: &str = "proposal.rejected";
pub const PROPOSAL_FAILED: &str = "proposal.failed";
pub const RECURRING_ADDED: &str = "recurring.added";
pub const RECURRING_CHANGED: &str = "recurring.changed";
pub const RECURRING_DELETED: &str = "recurring.deleted";
pub const RECURRING_CONFIRMED: &str = "recurring.confirmed";
pub const RECURRING_DISMISSED: &str = "recurring.dismissed";
pub const RECURRING_UNDONE: &str = "recurring.undone";
/// A transaction made from a received message, by the pipeline or a person.
pub const MAIL_CREATED: &str = "mail.created";
/// A received message tied to a transaction a person picked.
pub const MAIL_ASSIGNED: &str = "mail.assigned";
/// A transaction made from mail, taken back.
pub const MAIL_UNDONE: &str = "mail.undone";
pub const MAIL_RULE_ADDED: &str = "mail.rule.added";
pub const MAIL_RULE_CHANGED: &str = "mail.rule.changed";
pub const MAIL_RULE_DELETED: &str = "mail.rule.deleted";
/// A transaction's details text written by a person.
pub const DETAILS_CHANGED: &str = "details.changed";
/// A reference document kept, edited or deleted by a person.
pub const REFERENCE_ADDED: &str = "reference.added";
pub const REFERENCE_CHANGED: &str = "reference.changed";
pub const REFERENCE_DELETED: &str = "reference.deleted";
/// A job over a reference document started, and its end with what it filed.
pub const REFERENCE_JOB_STARTED: &str = "reference.job_started";
pub const REFERENCE_JOB_FINISHED: &str = "reference.job_finished";
/// A tool an MCP client or the assistant called, read or propose, and how it ended.
pub const TOOL_CALLED: &str = "tool.called";
