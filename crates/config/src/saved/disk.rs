use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::env::Env;
use crate::file::read_file;
use crate::{ConfigError, Overrides};

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Document {
    pub revision: u64,
    pub settings: BTreeMap<String, String>,
}

pub(super) fn path(
    args: &Overrides,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Result<PathBuf, ConfigError> {
    let env = Env::new(lookup);
    let file = read_file(args.config.as_deref(), &env)?;
    let directory = env.choose_or(
        args.data_dir.clone(),
        "FGBUDGET_DATA_DIR",
        file.data_dir,
        PathBuf::from("data"),
    )?;
    Ok(directory.join("settings.toml"))
}

pub(crate) fn read_for(
    args: &Overrides,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Result<Document, ConfigError> {
    read(&path(args, lookup)?)
}

pub(super) fn read(path: &Path) -> Result<Document, ConfigError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Document::default());
        }
        Err(_) => return Err(ConfigError::new("could not read saved settings")),
    };
    if text.len() > 1_048_576 {
        return Err(ConfigError::new("saved settings exceed the size limit"));
    }
    let document: Document =
        toml::from_str(&text).map_err(|_| ConfigError::new("invalid saved settings"))?;
    for (key, value) in &document.settings {
        ensure_entry(key, value)?;
    }
    Ok(document)
}

pub(super) fn ensure_entry(key: &str, value: &str) -> Result<(), ConfigError> {
    if !super::view::is_editable(key) {
        return Err(ConfigError::new("unknown or bootstrap-only setting"));
    }
    if value.len() > 16_384 || value.trim().is_empty() || value.contains('\0') {
        return Err(ConfigError::new(
            "setting values must contain 1 to 16384 bytes without nulls",
        ));
    }
    Ok(())
}

pub(super) fn write(path: &Path, document: &Document) -> Result<(), ConfigError> {
    let text = toml::to_string(document)
        .map_err(|_| ConfigError::new("could not encode saved settings"))?;
    if text.len() > 1_048_576 {
        return Err(ConfigError::new("saved settings exceed the size limit"));
    }
    let parent = path
        .parent()
        .ok_or_else(|| ConfigError::new("saved settings need a directory"))?;
    std::fs::create_dir_all(parent)
        .map_err(|_| ConfigError::new("could not create settings directory"))?;
    let temporary = path.with_extension("toml.pending");
    let result = (|| {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temporary, path)?;
        std::fs::File::open(parent)?.sync_all()
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result.map_err(|_: std::io::Error| ConfigError::new("could not persist saved settings"))
}
