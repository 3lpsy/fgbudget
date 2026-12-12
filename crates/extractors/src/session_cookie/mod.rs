mod cookie;
mod own_request;

#[cfg(test)]
mod tests;

pub use cookie::{Carried, SessionCookie};
pub use own_request::REQUEST_HEADER;
