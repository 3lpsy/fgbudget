use chrono::{DateTime, NaiveDate, Utc};
use fgbudget_orm::reference_document::Model;

use crate::{DocumentState, Lifespan, ReferenceError};

/// How a document's text arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Paste,
    /// A text file read in the browser; only its name is kept beside the text.
    Upload,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Paste => "paste",
            Self::Upload => "upload",
        }
    }

    fn parse(text: &str) -> Result<Self, ReferenceError> {
        match text {
            "paste" => Ok(Self::Paste),
            "upload" => Ok(Self::Upload),
            _ => Err(ReferenceError::Stored("source")),
        }
    }
}

/// A document as kept. `text` is empty when it was read without it, as a list reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub id: String,
    pub title: String,
    pub source: Source,
    pub file_name: Option<String>,
    pub text: String,
    pub chars: u32,
    pub lines: u32,
    pub lifespan: Lifespan,
    pub context_terms: Vec<String>,
    pub created_by: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub done_at: Option<DateTime<Utc>>,
}

impl Document {
    pub(crate) fn from_row(row: Model) -> Result<Self, ReferenceError> {
        let terms = serde_json::from_str(&row.context_terms)
            .map_err(|_| ReferenceError::Stored("context terms"))?;
        Ok(Self {
            lifespan: Lifespan::stored(&row.lifespan, row.keep_until.as_deref())?,
            source: Source::parse(&row.source)?,
            chars: u32::try_from(row.chars).unwrap_or_default(),
            lines: u32::try_from(row.lines).unwrap_or_default(),
            context_terms: terms,
            id: row.id,
            title: row.title,
            file_name: row.file_name,
            text: row.text,
            created_by: row.created_by,
            created_at: row.created_at,
            updated_at: row.updated_at,
            done_at: row.done_at,
        })
    }

    pub fn state(&self, today: NaiveDate, expiring_days: u32) -> DocumentState {
        DocumentState::of(self.lifespan, self.done_at.is_some(), today, expiring_days)
    }
}

/// A document to keep. Its parts are cleaned by the caller with this crate's `clean_*`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDocument {
    pub title: String,
    pub source: Source,
    pub file_name: Option<String>,
    pub text: crate::CleanText,
    pub lifespan: Lifespan,
    pub context_terms: Vec<String>,
    pub created_by: Option<String>,
}

/// What an edit replaces; `None` keeps. A new lifespan uses a done document again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentEdit {
    pub title: Option<String>,
    pub text: Option<crate::CleanText>,
    pub lifespan: Option<Lifespan>,
    pub context_terms: Option<Vec<String>>,
}

impl DocumentEdit {
    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.text.is_none()
            && self.lifespan.is_none()
            && self.context_terms.is_none()
    }
}
