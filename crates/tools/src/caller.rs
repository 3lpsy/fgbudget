use fgbudget_auth::Actor;
use fgbudget_proposals::Origin;

/// Who calls a tool. The transport builds it from what it authenticated; nothing in a call's
/// arguments changes it.
#[derive(Debug, Clone)]
pub struct Caller {
    pub actor: Actor,
    /// What the proposals and the activity log name as the source: `Mcp`, `Assistant`.
    pub origin: Origin,
    /// The API key's id, a conversation's: stored on a proposal and in the log, never a secret.
    pub origin_ref: Option<String>,
    /// The transport's own switch for proposals (`mcp.allow_proposals`).
    pub may_propose: bool,
}

impl Caller {
    /// Whether the propose tools are open to this caller: its transport allows them and its
    /// actor may propose. Proposals being on is the tools' own check.
    pub fn is_proposer(&self) -> bool {
        self.may_propose && self.actor.is_proposer()
    }
}
