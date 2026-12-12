mod disk;
mod service;
mod view;

pub(crate) use disk::read_for;
pub use service::SavedConfig;
pub use view::{SettingValue, SettingsSnapshot};

#[cfg(test)]
mod tests;
