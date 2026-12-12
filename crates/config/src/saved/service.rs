use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::known::VARIABLES;
use crate::load::resolve;
use crate::{Config, ConfigError, Overrides, Report};

use super::disk::{self, Document};
use super::view::{self, SettingsSnapshot};

pub struct SavedConfig {
    args: Overrides,
    environment: BTreeMap<String, String>,
    path: PathBuf,
    active: Report,
    active_saved: BTreeMap<String, String>,
    document: Mutex<Document>,
}

impl SavedConfig {
    pub fn open(
        args: Overrides,
        lookup: impl Fn(&str) -> Option<String>,
    ) -> Result<(Config, Self), ConfigError> {
        let environment: BTreeMap<_, _> = VARIABLES
            .iter()
            .filter_map(|key| Some(((*key).to_owned(), lookup(key)?)))
            .collect();
        let lookup = |key: &str| environment.get(key).cloned();
        let path = disk::path(&args, &lookup)?;
        let document = disk::read(&path)?;
        let (config, active) = resolve(args.clone(), &lookup, &document.settings, false)?;
        Ok((
            config,
            Self {
                args,
                environment,
                path,
                active,
                active_saved: document.settings.clone(),
                document: Mutex::new(document),
            },
        ))
    }

    pub fn snapshot(&self) -> Result<SettingsSnapshot, ConfigError> {
        let document = self
            .document
            .lock()
            .map_err(|_| ConfigError::new("settings lock unavailable"))?;
        self.view(&document)
    }

    pub fn update(
        &self,
        revision: u64,
        changes: BTreeMap<String, Option<String>>,
    ) -> Result<SettingsSnapshot, ConfigError> {
        if changes.is_empty() || changes.len() > 256 {
            return Err(ConfigError::new("change between 1 and 256 settings"));
        }
        let mut document = self
            .document
            .lock()
            .map_err(|_| ConfigError::new("settings lock unavailable"))?;
        if revision != document.revision {
            return Err(ConfigError::new("settings changed; refresh before saving"));
        }
        let mut candidate = Document {
            revision: revision
                .checked_add(1)
                .ok_or_else(|| ConfigError::new("settings revision exhausted"))?,
            settings: document.settings.clone(),
        };
        for (key, value) in changes {
            if !view::is_editable(&key) {
                return Err(ConfigError::new("unknown or bootstrap-only setting"));
            }
            match value {
                Some(value) => {
                    disk::ensure_entry(&key, &value)
                        .map_err(|error| ConfigError::about(&key, error.to_string()))?;
                    candidate.settings.insert(key, value);
                }
                None => {
                    candidate.settings.remove(&key);
                }
            }
        }
        let saved_first = |key: &str| {
            candidate
                .settings
                .get(key)
                .cloned()
                .or_else(|| self.environment.get(key).cloned())
        };
        let (checked, _) = resolve(self.args.clone(), &saved_first, &candidate.settings, true)?;
        crate::check_files(&checked)?;
        let answer = self.view(&candidate)?;
        disk::write(&self.path, &candidate)?;
        *document = candidate;
        Ok(answer)
    }

    fn view(&self, document: &Document) -> Result<SettingsSnapshot, ConfigError> {
        let lookup = |key: &str| self.environment.get(key).cloned();
        let (_, next) = resolve(self.args.clone(), &lookup, &document.settings, false)?;
        let mut snapshot =
            view::snapshot(document.revision, &document.settings, &self.active, &next);
        for entry in &mut snapshot.entries {
            if entry.secret && !matches!(entry.source, crate::Source::Env | crate::Source::Flag) {
                entry.pending |=
                    self.active_saved.get(&entry.key) != document.settings.get(&entry.key);
            }
        }
        Ok(snapshot)
    }
}
