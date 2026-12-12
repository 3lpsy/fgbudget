use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;

const DEFAULT_PAGE_SIZE: u32 = 50;
const DEFAULT_MAX_PAGE_SIZE: u32 = 500;
/// The most rows one request may ever ask for, whatever a deployment sets.
const PAGE_SIZE_CEILING: u32 = 5_000;

/// The `[api]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ApiFile {
    pub default_page_size: Option<u32>,
    pub max_page_size: Option<u32>,
}

/// How fgbudget's own API pages its lists: the rows a request gets when it names no `size`,
/// and the most it may ask for. No list answers more than `max_page_size` rows by cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Api {
    pub default_page_size: u32,
    pub max_page_size: u32,
}

impl Default for Api {
    fn default() -> Self {
        Self {
            default_page_size: DEFAULT_PAGE_SIZE,
            max_page_size: DEFAULT_MAX_PAGE_SIZE,
        }
    }
}

pub(crate) fn resolve(file: ApiFile, env: &Env) -> Result<Api, ConfigError> {
    let max_page_size = env.number(
        "FGBUDGET_API_MAX_PAGE_SIZE",
        file.max_page_size,
        DEFAULT_MAX_PAGE_SIZE,
        1..=PAGE_SIZE_CEILING,
    )?;
    // A maximum set below the built-in default lowers the default with it.
    let default_page_size = env.number(
        "FGBUDGET_API_DEFAULT_PAGE_SIZE",
        file.default_page_size,
        DEFAULT_PAGE_SIZE.min(max_page_size),
        1..=PAGE_SIZE_CEILING,
    )?;
    if default_page_size > max_page_size {
        return Err(ConfigError::new(
            "FGBUDGET_API_DEFAULT_PAGE_SIZE must not be above FGBUDGET_API_MAX_PAGE_SIZE",
        ));
    }
    Ok(Api {
        default_page_size,
        max_page_size,
    })
}
