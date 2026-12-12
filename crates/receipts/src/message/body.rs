use mail_parser::{Message, PartType};

use crate::message::MessageLimits;
use crate::message::html;
use crate::text::tidy;

/// Where the body text came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodySource {
    Plain,
    /// An HTML part reduced to its text.
    Html,
    /// The message has no readable text part.
    None,
}

/// The best text of a message: plain lines, no markup, no control characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body {
    pub text: String,
    pub source: BodySource,
    /// The text was longer than `max_body_chars` and was cut there.
    pub is_truncated: bool,
}

impl Body {
    fn none() -> Self {
        Self {
            text: String::new(),
            source: BodySource::None,
            is_truncated: false,
        }
    }
}

/// text/plain when one has text, else text/html reduced to text, else the same from the first
/// attached message, which is where a forward-as-attachment keeps the receipt.
pub(crate) fn best(message: &Message<'_>, limits: &MessageLimits) -> Body {
    if let Some(body) = own(message, limits) {
        return body;
    }
    message
        .parts
        .iter()
        .find_map(|part| match &part.body {
            PartType::Message(attached) => own(attached, limits),
            _ => None,
        })
        .unwrap_or_else(Body::none)
}

fn own(message: &Message<'_>, limits: &MessageLimits) -> Option<Body> {
    let part = |id: &u32| message.parts.get(usize::try_from(*id).ok()?);
    let plain = message.text_body.iter().filter_map(part).find_map(|part| {
        let PartType::Text(text) = &part.body else {
            return None;
        };
        let tidied = tidy(text, limits.max_body_chars);
        (!tidied.text.is_empty()).then_some((tidied, BodySource::Plain))
    });
    let reduced = || {
        message.html_body.iter().filter_map(part).find_map(|part| {
            let PartType::Html(markup) = &part.body else {
                return None;
            };
            let tidied = tidy(&html::to_text(markup), limits.max_body_chars);
            (!tidied.text.is_empty()).then_some((tidied, BodySource::Html))
        })
    };
    let (tidied, source) = plain.or_else(reduced)?;
    Some(Body {
        text: tidied.text,
        source,
        is_truncated: tidied.is_truncated,
    })
}
