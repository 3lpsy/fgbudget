use async_trait::async_trait;
use fgbudget_assistant::{ToolAnswer, ToolClass, ToolSpec, Toolbox};
use fgbudget_handlers::AppState;
use fgbudget_tools::{Caller, Class, Outcome, Tool};
use serde_json::Value;

/// The tool that names other budgets: a conversation is about one, so it is never offered.
const HIDDEN: &str = "list_budgets";
const BUDGET: &str = "budget";

/// The tool layer for one conversation: the tools its caller is offered, each bound to the
/// conversation's budget, which the model neither sees nor chooses.
pub(crate) struct BudgetTools {
    state: AppState,
    caller: Caller,
    budget: String,
    specs: Vec<ToolSpec>,
}

impl BudgetTools {
    pub(crate) fn new(state: &AppState, caller: Caller, budget: &str) -> Self {
        let specs = fgbudget_tools::offered(state, &caller)
            .into_iter()
            .filter(|tool| tool.name != HIDDEN)
            .filter_map(spec)
            .collect();
        Self {
            state: state.clone(),
            caller,
            budget: budget.to_owned(),
            specs,
        }
    }

    pub(crate) fn is_proposing(&self) -> bool {
        self.specs
            .iter()
            .any(|spec| spec.class == ToolClass::Propose)
    }
}

fn spec(tool: &Tool) -> Option<ToolSpec> {
    Some(ToolSpec {
        name: tool.name.to_owned(),
        description: tool.description.to_owned(),
        parameters: without_budget(tool.input_schema()),
        class: match tool.class {
            Class::Read => ToolClass::Read,
            Class::Propose => ToolClass::Propose,
            Class::Write => return None,
        },
    })
}

// The schema the model is shown: the tool's own, less the budget the server fills in.
fn without_budget(mut schema: Value) -> Value {
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        properties.remove(BUDGET);
    }
    if let Some(required) = schema.get_mut("required").and_then(Value::as_array_mut) {
        required.retain(|name| name != BUDGET);
    }
    schema
}

#[async_trait]
impl Toolbox for BudgetTools {
    fn tools(&self) -> &[ToolSpec] {
        &self.specs
    }

    /// The model's arguments with the conversation's budget set over any it wrote.
    async fn call(&self, name: &str, arguments: Value) -> ToolAnswer {
        if !self.specs.iter().any(|spec| spec.name == name) {
            return ToolAnswer::Refused {
                code: "unknown-tool".into(),
                message: "This tool is unavailable in this conversation".into(),
            };
        }
        let Value::Object(mut arguments) = arguments else {
            return ToolAnswer::Refused {
                code: "invalid".to_owned(),
                message: "The arguments must be a JSON object".to_owned(),
            };
        };
        arguments.insert(BUDGET.to_owned(), Value::String(self.budget.clone()));
        let called =
            fgbudget_tools::call(&self.state, &self.caller, name, Value::Object(arguments));
        match called.await {
            Ok(Outcome::Done(answer)) => ToolAnswer::Done(Value::Object(answer)),
            Ok(Outcome::Refused { code, message }) => ToolAnswer::Refused { code, message },
            Ok(Outcome::Failed) => ToolAnswer::Failed,
            Err(_) => ToolAnswer::Refused {
                code: "unknown-tool".to_owned(),
                message: "There is no such tool".to_owned(),
            },
        }
    }
}
