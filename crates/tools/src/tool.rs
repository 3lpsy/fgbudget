use serde_json::Value as Json;

use crate::read::Read;
use crate::schema::{Prop, object_schema};

/// The effect a tool can have on a budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Read,
    Propose,
    Write,
}

impl Class {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Write => "write",
            Self::Read => "read",
            Self::Propose => "propose",
        }
    }
}

/// The optional feature a tool needs switched on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Need {
    Recurring,
    Reference,
    ReferencePdf,
    Bank,
    Categorizer,
    Admin,
    /// The bank and inbox services.
    Inbox,
    Mail,
    Proposals,
    DirectWrites,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Job {
    Read(Read),
    Write(crate::write::Write),
    /// Files a proposal of this kind, the action's `type`.
    Propose(&'static str),
    ProposeChange(&'static str),
    Change(&'static str),
}

/// One tool as every transport lists it.
#[derive(Debug)]
pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub class: Class,
    pub(crate) needs: &'static [Need],
    pub(crate) props: &'static [Prop],
    pub(crate) job: Job,
}

impl Tool {
    /// The JSON Schema of the arguments, the same props `call` checks them against.
    pub fn input_schema(&self) -> Json {
        object_schema(self.props)
    }

    pub fn is_destructive(&self) -> bool {
        matches!(
            self.job,
            Job::Change(_)
                | Job::Write(
                    crate::write::Write::SetCategory
                        | crate::write::Write::SetPayee
                        | crate::write::Write::SetCleared
                )
        )
    }

    pub fn is_read_only(&self) -> bool {
        self.class == Class::Read
    }
}
