use serde::{Deserialize, Serialize};
use validator::Validate;

/// What a list request asks for. `page` is 0-based. Field defaults let a partial query string parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Validate, Serialize, Deserialize)]
pub struct Pagination {
    #[serde(default)]
    #[validate(range(max = 65536, message = "Page must be at most 65536"))]
    pub page: u32,
    #[serde(default = "default_size")]
    #[validate(range(min = 1, max = 1000, message = "Size must be between 1 and 1000"))]
    pub size: u32,
}

fn default_size() -> u32 {
    10
}

impl Default for Pagination {
    fn default() -> Self {
        Self {
            page: 0,
            size: default_size(),
        }
    }
}

/// What a list response reports back. `total` counts every matching row, not the page's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paginator {
    pub page: u32,
    pub size: u32,
    pub pages: u32,
    pub total: u64,
}

impl Paginator {
    pub fn new(pagination: &Pagination, total: u64) -> Self {
        let pages = total.div_ceil(u64::from(pagination.size.max(1)));
        Self {
            page: pagination.page,
            size: pagination.size,
            pages: u32::try_from(pages).unwrap_or(u32::MAX),
            total,
        }
    }
}
