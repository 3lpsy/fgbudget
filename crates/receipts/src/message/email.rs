use chrono::{DateTime, Utc};

use crate::message::{Attachment, Body, Forwarded, Head};

/// One address of a header: lower-cased address, cleaned display name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mailbox {
    pub name: Option<String>,
    pub address: String,
}

/// A parsed message. Every string is cleaned and capped; nothing here was fetched, rendered
/// or executed, and nothing is trusted until `admit` has passed its head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email {
    /// The From header, the envelope sender and the verdicts.
    pub head: Head,
    pub to: Vec<String>,
    pub subject: String,
    pub date: Option<DateTime<Utc>>,
    pub message_id: Option<String>,
    /// The original message's sender and date, when the mail is a recognisable forward.
    pub forwarded: Option<Forwarded>,
    pub body: Body,
    pub attachments: Vec<Attachment>,
}
