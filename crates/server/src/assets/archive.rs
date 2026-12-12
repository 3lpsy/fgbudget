mod read;
mod ustar;
pub(super) use read::{MAX_ARCHIVE, decode};

#[cfg(test)]
mod tests;
