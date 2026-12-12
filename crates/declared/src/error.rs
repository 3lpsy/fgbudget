use std::fmt;

use fgbudget_actual_file::BudgetFileError;
use fgbudget_changes::ChangeError;
use fgbudget_file_store::InvalidFileId;
use fgbudget_open_budgets::RegistryError;
use sea_orm::DbErr;

/// One rule a declaration breaks: the file, the field and the rule. Never an amount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub file: String,
    /// The field, such as `category_groups[1].categories[0].key`, or `line 12`.
    pub path: String,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            write!(f, "{}: {}", self.file, self.message)
        } else {
            write!(f, "{}: {}: {}", self.file, self.path, self.message)
        }
    }
}

fn lines(problems: &[Problem]) -> String {
    let lines: Vec<String> = problems.iter().map(Problem::to_string).collect();
    lines.join("; ")
}

/// Why declared budgets were not read, planned or applied.
#[derive(Debug, thiserror::Error)]
pub enum DeclaredError {
    /// The files break a rule. Nothing was planned or written.
    #[error("invalid declaration: {}", lines(.0))]
    Invalid(Vec<Problem>),
    /// The configured path is not repeated: the file name inside the directory is enough.
    #[error("could not read {what}")]
    Read {
        what: String,
        #[source]
        source: std::io::Error,
    },
    /// The budget's state forbids what the declaration asks.
    #[error("{0}")]
    Refused(String),
    #[error("budget {key}")]
    Budget {
        key: String,
        #[source]
        source: Box<DeclaredError>,
    },
    #[error(transparent)]
    Registry(#[from] RegistryError),
    #[error(transparent)]
    Change(#[from] ChangeError),
    #[error(transparent)]
    BudgetRead(#[from] fgbudget_actual_queries::QueryError),
    #[error(transparent)]
    Query(#[from] fgbudget_queries::QueryError),
    #[error(transparent)]
    BudgetFile(#[from] BudgetFileError),
    #[error(transparent)]
    FileId(#[from] InvalidFileId),
    #[error("budget database: {0}")]
    Db(#[from] DbErr),
    #[error("data directory: {0}")]
    Io(#[from] std::io::Error),
}

impl DeclaredError {
    pub(crate) fn in_budget(self, key: &str) -> Self {
        match self {
            // A broken rule already names its file.
            Self::Invalid(problems) => Self::Invalid(problems),
            source => Self::Budget {
                key: key.to_owned(),
                source: Box::new(source),
            },
        }
    }
}
