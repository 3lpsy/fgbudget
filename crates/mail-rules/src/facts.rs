/// What rules can look at in one message, lower-cased once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    pub sender: Option<String>,
    pub forwarder: Option<String>,
    pub recipients: Vec<String>,
    pub subject: String,
}

impl Facts {
    pub fn new(
        sender: Option<&str>,
        forwarder: Option<&str>,
        recipients: &[String],
        subject: &str,
    ) -> Self {
        let lower = |text: &str| text.trim().to_lowercase();
        Self {
            sender: sender.map(lower),
            forwarder: forwarder.map(lower),
            recipients: recipients.iter().map(|address| lower(address)).collect(),
            subject: subject.to_lowercase(),
        }
    }

    /// The sender's domain: what follows its last `@`.
    pub(crate) fn sender_domain(&self) -> Option<&str> {
        self.sender
            .as_deref()?
            .rsplit_once('@')
            .map(|(_, domain)| domain)
    }
}
