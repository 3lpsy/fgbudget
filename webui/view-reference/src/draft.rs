use fgbudget_webui_model::{
    Date, MAX_REFERENCE_TERMS, MAX_REFERENCE_TITLE_CHARS, ReferenceDocument, ReferenceLifespan,
    ReferencePatch, ReferenceSource, ReferenceStoreInput, terms_of,
};

/// The file kinds a document is read from; the browser reads it and only the text is sent.
const TEXT_FILES: [&str; 3] = [".txt", ".csv", ".tsv"];

/// Whether a file's name says it is text the page can read.
pub(crate) fn is_text_file(name: &str) -> bool {
    let lower = name.to_lowercase();
    TEXT_FILES.iter().any(|end| lower.ends_with(end))
}

/// What the add and edit forms hold, as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DocumentDraft {
    pub title: String,
    pub text: String,
    /// The file the text was read from, when it was.
    pub file_name: Option<String>,
    pub lifespan: ReferenceLifespan,
    /// `YYYY-MM-DD`, for a lifespan until a day.
    pub until: String,
    /// Comma separated.
    pub terms: String,
}

impl DocumentDraft {
    /// The edit form of a kept document: its title, lifespan and terms.
    pub fn of(document: &ReferenceDocument) -> Self {
        Self {
            title: document.title.clone(),
            text: String::new(),
            file_name: document.file_name.clone(),
            lifespan: document.lifespan,
            until: document
                .until
                .map(|day| day.to_string())
                .unwrap_or_default(),
            terms: document.context_terms.join(", "),
        }
    }

    fn title(&self) -> Result<String, &'static str> {
        let title = self.title.trim();
        match title.chars().count() {
            0 => Err("Give the document a title"),
            count if count > MAX_REFERENCE_TITLE_CHARS => Err("A title is 120 characters at most"),
            _ => Ok(title.to_owned()),
        }
    }

    fn until(&self, today: Date) -> Result<Option<Date>, &'static str> {
        if self.lifespan != ReferenceLifespan::Until {
            return Ok(None);
        }
        match self.until.trim().parse::<Date>() {
            Ok(day) if day.days() >= today.days() => Ok(Some(day)),
            Ok(_) => Err("Keep it until today or a later day"),
            Err(_) => Err("Pick the last day it is used"),
        }
    }

    fn terms(&self) -> Result<Vec<String>, &'static str> {
        let terms = terms_of(&self.terms);
        if terms.len() > MAX_REFERENCE_TERMS {
            return Err("At most 10 terms");
        }
        if terms
            .iter()
            .any(|term| !(2..=60).contains(&term.chars().count()))
        {
            return Err("A term is 2 to 60 characters");
        }
        Ok(terms)
    }

    /// A new document as the server takes it, or why not. `max_chars` is the server's bound.
    pub fn input(&self, today: Date, max_chars: u32) -> Result<ReferenceStoreInput, String> {
        let title = self.title()?;
        let text = self.text.trim();
        if text.is_empty() {
            return Err("Paste the text or choose a file".to_owned());
        }
        if text.chars().count() > max_chars as usize {
            return Err(format!("A document holds {max_chars} characters at most"));
        }
        Ok(ReferenceStoreInput {
            title,
            source: match self.file_name {
                Some(_) => ReferenceSource::Upload,
                None => ReferenceSource::Paste,
            },
            file_name: self.file_name.clone(),
            text: text.to_owned(),
            lifespan: self.lifespan,
            until: self.until(today)?,
            context_terms: self.terms()?,
        })
    }

    /// What an edit of `kept` changes. The lifespan goes only when it changed or `kept` is no
    /// longer used, since a lifespan sent starts its use over.
    pub fn patch(
        &self,
        kept: &ReferenceDocument,
        today: Date,
    ) -> Result<ReferencePatch, &'static str> {
        let until = self.until(today)?;
        let is_new = self.lifespan != kept.lifespan || until != kept.until;
        let is_renewed = is_new || !kept.state.is_used();
        Ok(ReferencePatch {
            title: Some(self.title()?),
            text: None,
            lifespan: is_renewed.then_some(self.lifespan),
            until: until.filter(|_| is_renewed),
            context_terms: Some(self.terms()?),
        })
    }
}
