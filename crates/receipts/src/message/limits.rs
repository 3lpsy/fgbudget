use crate::message::MessageError;

/// Bounds on one message. Anything beyond them is refused, never cut to fit, except the body
/// text, which is cut and marked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageLimits {
    pub max_bytes: usize,
    /// The message's own header block, up to its first blank line: read before anything else.
    pub max_header_bytes: usize,
    /// MIME parts in all, counting those of attached messages.
    pub max_parts: usize,
    /// Levels of multipart and attached-message nesting.
    pub max_depth: usize,
    pub max_body_chars: usize,
    /// The largest PDF or image whose bytes are kept; a larger one is listed without them.
    pub max_attachment_bytes: usize,
}

impl Default for MessageLimits {
    fn default() -> Self {
        Self {
            max_bytes: 16 * 1024 * 1024,
            max_header_bytes: 256 * 1024,
            max_parts: 64,
            max_depth: 8,
            max_body_chars: 100_000,
            max_attachment_bytes: 8 * 1024 * 1024,
        }
    }
}

impl MessageLimits {
    pub(crate) fn ensure_valid(&self) -> Result<(), MessageError> {
        if self.max_bytes == 0 {
            return Err(MessageError::Limit("the size limit is zero"));
        }
        if !(1024..=1024 * 1024).contains(&self.max_header_bytes) {
            return Err(MessageError::Limit(
                "the header limit is not 1 KiB to 1 MiB",
            ));
        }
        if !(1..=1000).contains(&self.max_parts) {
            return Err(MessageError::Limit("the part count is not 1 to 1000"));
        }
        if !(1..=32).contains(&self.max_depth) {
            return Err(MessageError::Limit("the depth is not 1 to 32"));
        }
        if self.max_body_chars == 0 {
            return Err(MessageError::Limit("the body limit is zero"));
        }
        Ok(())
    }
}
