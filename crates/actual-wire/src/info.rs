use serde::{Deserialize, Serialize};

/// The package name upstream's server reports; clients know the server by it.
pub const BUILD_NAME: &str = "@actual-app/sync-server";
pub const BUILD_DESCRIPTION: &str = "actual syncing server";

/// The answer of `GET /info`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Info {
    pub build: Build,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Build {
    pub name: String,
    pub description: String,
    /// The Actual release the server stands in for, which clients compare to their own.
    pub version: String,
}

impl Info {
    /// Upstream's name and description with the given Actual release.
    pub fn new(version: impl Into<String>) -> Self {
        Self {
            build: Build {
                name: BUILD_NAME.to_owned(),
                description: BUILD_DESCRIPTION.to_owned(),
                version: version.into(),
            },
        }
    }
}
