use std::fmt;

use fgbudget_categorizer::clean;
use mail_parser::{MessagePart, MimeHeaders, PartType};

use crate::message::MessageLimits;

const MAX_NAME_CHARS: usize = 120;
const MAX_TYPE_CHARS: usize = 80;

/// What an attachment claims to be. Nothing here opened it to check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentKind {
    Pdf,
    Image,
    /// An attached email, as a forward-as-attachment sends.
    Message,
    Other,
}

/// One attachment, listed. PDF and image bytes are kept for a later step; this crate never
/// interprets them.
#[derive(Clone, PartialEq, Eq)]
pub struct Attachment {
    pub name: Option<String>,
    /// The declared `type/subtype`, lower-cased.
    pub content_type: String,
    pub kind: AttachmentKind,
    /// Decoded size in bytes.
    pub size: usize,
    /// Present for a PDF or image within `max_attachment_bytes`.
    pub bytes: Option<Vec<u8>>,
}

// The bytes stay out of logs: a derived Debug would print every one.
impl fmt::Debug for Attachment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Attachment")
            .field("name", &self.name)
            .field("content_type", &self.content_type)
            .field("kind", &self.kind)
            .field("size", &self.size)
            .field("has_bytes", &self.bytes.is_some())
            .finish()
    }
}

pub(crate) fn describe(part: &MessagePart<'_>, limits: &MessageLimits) -> Attachment {
    let content_type = part
        .content_type()
        .map(|content_type| {
            let subtype = content_type.subtype().unwrap_or("octet-stream");
            let declared = format!("{}/{subtype}", content_type.ctype());
            clean(&declared.to_ascii_lowercase(), MAX_TYPE_CHARS)
        })
        .unwrap_or_else(|| "application/octet-stream".to_owned());
    let kind = match (&part.body, content_type.as_str()) {
        (PartType::Message(_), _) => AttachmentKind::Message,
        (_, "application/pdf") => AttachmentKind::Pdf,
        (_, "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/heic") => {
            AttachmentKind::Image
        }
        _ => AttachmentKind::Other,
    };
    let contents = part.contents();
    let is_kept = matches!(kind, AttachmentKind::Pdf | AttachmentKind::Image)
        && contents.len() <= limits.max_attachment_bytes;
    Attachment {
        name: part
            .attachment_name()
            .map(|name| clean(name, MAX_NAME_CHARS))
            .filter(|name| !name.is_empty()),
        content_type,
        kind,
        size: contents.len(),
        bytes: is_kept.then(|| contents.to_vec()),
    }
}
