use std::collections::HashMap;

use super::{Action, Condition};
use crate::error::RuleError;
use crate::model::{RuleRow, RuleSpec};

/// `payee_mapping` and `category_mapping` in one map, id to the id it now stands for.
pub type Mappings = HashMap<String, String>;

/// When a rule runs: every `Pre` rule, then every `Default`, then every `Post`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Pre,
    Default,
    Post,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionsOp {
    And,
    Or,
}

#[derive(Debug, Clone)]
struct Body {
    conditions: Vec<Condition>,
    actions: Vec<Action>,
}

/// A stored rule, ready to run. One that upstream's constructor would refuse stays in the set
/// with its reason, matches nothing and does nothing.
#[derive(Debug, Clone)]
pub struct Rule {
    pub id: String,
    pub stage: Stage,
    pub conditions_op: ConditionsOp,
    body: Result<Body, RuleError>,
}

impl Rule {
    pub fn from_row(row: &RuleRow, mappings: &Mappings) -> Self {
        match RuleSpec::parse(row) {
            Ok(spec) => Self::from_spec(&spec, mappings),
            Err(error) => Self {
                id: row.id.clone(),
                stage: stage(row.stage.as_deref()),
                conditions_op: conditions_op(row.conditions_op.as_deref()),
                body: Err(error),
            },
        }
    }

    pub fn from_spec(spec: &RuleSpec, mappings: &Mappings) -> Self {
        let body = (|| {
            Ok(Body {
                conditions: spec
                    .conditions
                    .iter()
                    .map(|c| Condition::compile(c, mappings))
                    .collect::<Result<_, _>>()?,
                actions: spec
                    .actions
                    .iter()
                    .map(|a| Action::compile(a, mappings))
                    .collect::<Result<_, _>>()?,
            })
        })();
        Self {
            id: spec.id.clone(),
            stage: stage(spec.stage.as_deref()),
            conditions_op: conditions_op(spec.conditions_op.as_deref()),
            body,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.body.is_ok()
    }

    pub fn invalid_reason(&self) -> Option<&RuleError> {
        self.body.as_ref().err()
    }

    pub fn conditions(&self) -> &[Condition] {
        self.body.as_ref().map_or(&[], |body| &body.conditions)
    }

    pub fn actions(&self) -> &[Action] {
        self.body.as_ref().map_or(&[], |body| &body.actions)
    }
}

// `cleanup` and `modify` are stage names from before the first release.
fn stage(name: Option<&str>) -> Stage {
    match name {
        Some("pre" | "cleanup" | "modify") => Stage::Pre,
        Some("post") => Stage::Post,
        _ => Stage::Default,
    }
}

// Anything but `or` is `and`, as upstream's `evalConditions` reads it.
fn conditions_op(name: Option<&str>) -> ConditionsOp {
    if name == Some("or") {
        ConditionsOp::Or
    } else {
        ConditionsOp::And
    }
}
