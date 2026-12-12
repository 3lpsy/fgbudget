use async_trait::async_trait;
use serde_json::Value;

/// What a tool does: reads, or files a proposal a person approves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolClass {
    Read,
    Propose,
}

/// One tool as the model is shown it. `parameters` is a JSON Schema object.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
    pub class: ToolClass,
}

/// How one call ended.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolAnswer {
    /// The tool's answer, a JSON object.
    Done(Value),
    /// Refused with the house's code and words the model can act on.
    Refused { code: String, message: String },
    /// The server's own fault; nothing about it is shown.
    Failed,
}

/// The tools of one turn, fixed for the person who asks before the turn starts. `call` is
/// only ever asked for a name `tools` holds, with an object of arguments.
#[async_trait]
pub trait Toolbox: Send + Sync {
    fn tools(&self) -> &[ToolSpec];
    async fn call(&self, name: &str, arguments: Value) -> ToolAnswer;
}
