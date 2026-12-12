#[cfg(any(feature = "standalone-trailer", test))]
mod archive;
mod bundle;
mod encoding;
mod file;
mod headers;
mod serve;
#[cfg(any(feature = "standalone-trailer", test))]
mod trailer;

#[cfg(test)]
mod tests;

pub(crate) use bundle::warm;
pub(crate) use headers::{policy, security_headers};
pub(crate) use serve::{UiDir, fallback};

#[cfg(feature = "standalone-trailer")]
pub(crate) use trailer::load;
