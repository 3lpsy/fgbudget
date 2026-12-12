//! The one data-fetch pattern of the UI.

mod accounts;
mod flight;
mod loaded;
mod paged;
mod resource;
mod search;
mod state;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use accounts::{AccountDirectory, use_account_directory, use_account_directory_provider};
pub use flight::is_any_loading;
pub use loaded::Loaded;
pub use paged::{PAGE_STEP, PagedList, use_paged_list};
pub use resource::{BackendResource, use_backend_resource};
pub use search::{Search, use_debounced, use_search};
pub use state::ResourceState;
