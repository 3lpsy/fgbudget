//! Reference data on the pretend server: read and changed as the server does, and empty or
//! refused as switched off on a server without the feature.
use async_trait::async_trait;

use crate::backend::FixtureBackend;
use crate::pages::{cut, nothing};
use crate::reference_rows::{
    DocumentRow, MAX_DOCUMENTS, check_lifespan, cleaned_terms, cleaned_text, now, passages,
    state_of,
};
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, Page, PageRequest, ReferenceApi, ReferenceContext, ReferenceContextInput,
    ReferenceDetail, ReferenceDocument, ReferenceJob, ReferenceJobInput, ReferencePassage,
    ReferencePatch, ReferenceQuery, ReferenceSource, ReferenceState, ReferenceStoreInput,
    ReferenceSummary,
};

fn title_of(raw: &str) -> Outcome<String> {
    let title = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    match title.chars().count() {
        0 => Err(BackendError::invalid("a document needs a title")),
        _ => Ok(title.chars().take(120).collect()),
    }
}

impl State {
    fn add_reference(&mut self, input: ReferenceStoreInput) -> Outcome<String> {
        if self.reference.documents.len() >= MAX_DOCUMENTS as usize {
            return Err(BackendError::Conflict(format!(
                "A budget keeps at most {MAX_DOCUMENTS} reference documents"
            )));
        }
        let is_text_file = |name: &str| {
            let lower = name.to_lowercase();
            [".txt", ".csv", ".tsv"]
                .iter()
                .any(|end| lower.ends_with(end))
        };
        match (input.source, input.file_name.as_deref()) {
            (ReferenceSource::Upload, Some(name)) if is_text_file(name) => {}
            (ReferenceSource::Paste, None) => {}
            _ => {
                return Err(BackendError::invalid(
                    "only .txt, .csv and .tsv files are read",
                ));
            }
        }
        check_lifespan(input.lifespan, input.until)?;
        let text = cleaned_text(&input.text)?;
        let at = now();
        let id = self.new_id("ref");
        let document = ReferenceDocument {
            id: id.clone(),
            title: title_of(&input.title)?,
            source: input.source,
            file_name: input.file_name,
            chars: u32::try_from(text.chars().count()).unwrap_or(0),
            lines: u32::try_from(text.lines().count()).unwrap_or(0),
            lifespan: input.lifespan,
            until: input.until,
            state: ReferenceState::Active,
            context_terms: cleaned_terms(&input.context_terms)?,
            created_at: at.clone(),
            updated_at: at,
            done_at: None,
        };
        self.reference
            .documents
            .insert(0, DocumentRow { document, text });
        Ok(id)
    }

    fn update_reference(&mut self, id: &str, patch: ReferencePatch) -> Outcome {
        let title = patch.title.as_deref().map(title_of).transpose()?;
        let text = patch.text.as_deref().map(cleaned_text).transpose()?;
        let terms = patch
            .context_terms
            .as_deref()
            .map(cleaned_terms)
            .transpose()?;
        if let Some(lifespan) = patch.lifespan {
            check_lifespan(lifespan, patch.until)?;
        }
        let row = self
            .reference
            .documents
            .iter_mut()
            .find(|row| row.document.id == id);
        let row = row.ok_or(BackendError::NotFound)?;
        let document = &mut row.document;
        if let Some(title) = title {
            document.title = title;
        }
        if let Some(text) = text {
            document.chars = u32::try_from(text.chars().count()).unwrap_or(0);
            document.lines = u32::try_from(text.lines().count()).unwrap_or(0);
            row.text = text;
        }
        if let Some(lifespan) = patch.lifespan {
            document.lifespan = lifespan;
            document.until = patch.until;
            document.done_at = None;
        }
        if let Some(terms) = terms {
            document.context_terms = terms;
        }
        document.updated_at = now();
        Ok(())
    }

    fn reference_context(&self, input: &ReferenceContextInput, format: &str) -> ReferenceContext {
        let payee = input.payee.to_lowercase();
        let magnitude = input.amount.unsigned_abs();
        let amount = format!("{}.{:02}", magnitude / 100, magnitude % 100);
        let words: Vec<&str> = payee
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| word.chars().count() >= 3)
            .collect();
        let score = |text: &str| {
            let lower = text.to_lowercase();
            let on_date =
                crate::reference_entries::dates(text, format).any(|date| date == input.date);
            words.iter().filter(|word| lower.contains(**word)).count()
                + 2 * usize::from(lower.contains(&amount))
                + 2 * usize::from(on_date)
        };
        let passages = self
            .reference
            .documents
            .iter()
            .filter(|row| state_of(&row.document).is_used())
            .filter(|row| {
                row.document
                    .context_terms
                    .iter()
                    .any(|term| payee.contains(term))
            })
            .flat_map(|row| {
                let mut found: Vec<_> = passages(&row.text)
                    .into_iter()
                    .map(|text| (score(&text), text))
                    .filter(|(score, _)| *score > 0)
                    .collect();
                found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
                found.into_iter().take(2).map(|(_, text)| ReferencePassage {
                    document_id: row.document.id.clone(),
                    title: row.document.title.clone(),
                    text,
                })
            })
            .collect();
        ReferenceContext { passages }
    }
}

#[async_trait(?Send)]
impl ReferenceApi for FixtureBackend {
    async fn reference_summary(&self) -> Outcome<ReferenceSummary> {
        let is_on = self.has_features;
        self.read(|state| match is_on {
            true => Ok(state.reference_summary()),
            false => Ok(ReferenceSummary::default()),
        })
    }

    async fn reference_page(
        &self,
        query: ReferenceQuery,
        page: PageRequest,
    ) -> Outcome<Page<ReferenceDocument>> {
        let is_on = self.has_features;
        self.read(|state| match is_on {
            true => cut(state.reference_listed(&query), &page, |row| row.id.clone()),
            false => nothing(&page),
        })
    }

    async fn reference_document(&self, id: &str) -> Outcome<ReferenceDetail> {
        let format = self.open_locale()?.date_format;
        self.read(|state| {
            self.ensure_feature()?;
            state.reference_detail(id, &format)
        })
    }

    async fn add_reference(&self, input: ReferenceStoreInput) -> Outcome<ReferenceDetail> {
        let format = self.open_locale()?.date_format;
        self.act(|state| {
            let id = state.add_reference(input)?;
            state.reference_detail(&id, &format)
        })
    }

    async fn update_reference(&self, id: &str, patch: ReferencePatch) -> Outcome<ReferenceDetail> {
        let format = self.open_locale()?.date_format;
        self.act(|state| {
            state.update_reference(id, patch)?;
            state.reference_detail(id, &format)
        })
    }

    async fn delete_reference(&self, id: &str) -> Outcome {
        self.act(|state| {
            let before = state.reference.documents.len();
            state
                .reference
                .documents
                .retain(|row| row.document.id != id);
            state.reference.jobs.retain(|job| job.document_id != id);
            match state.reference.documents.len() < before {
                true => Ok(()),
                false => Err(BackendError::NotFound),
            }
        })
    }

    async fn start_reference_job(
        &self,
        id: &str,
        input: ReferenceJobInput,
    ) -> Outcome<ReferenceJob> {
        let format = self.open_locale()?.date_format;
        let by = self.viewer();
        let use_model = input.use_model && self.has_features;
        self.act(|state| state.run_reference_job(id, input, use_model, by, &format))
    }

    async fn reference_job(&self, id: &str) -> Outcome<ReferenceJob> {
        self.read(|state| {
            self.ensure_feature()?;
            let found = state.reference.jobs.iter().find(|job| job.id == id);
            found.cloned().ok_or(BackendError::NotFound)
        })
    }

    async fn reference_context(&self, input: ReferenceContextInput) -> Outcome<ReferenceContext> {
        let format = self.open_locale()?.date_format;
        self.read(|state| {
            self.ensure_feature()?;
            Ok(state.reference_context(&input, &format))
        })
    }
}
