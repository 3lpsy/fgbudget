mod address;
mod admit;
mod attachment;
mod body;
mod email;
mod error;
mod forwarded;
mod head;
mod html;
mod limits;
mod parse;
mod verdict;

pub use admit::{Allowlist, Rejection, SenderPolicy, admit};
pub use attachment::{Attachment, AttachmentKind};
pub use body::{Body, BodySource};
pub use email::{Email, Mailbox};
pub use error::{MessageError, PolicyError};
pub use forwarded::Forwarded;
pub use head::{Head, head};
pub use limits::MessageLimits;
pub use parse::parse;
pub use verdict::{AuthResults, Check, Verdict, Verdicts};

#[cfg(test)]
mod tests;
