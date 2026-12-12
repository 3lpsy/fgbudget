mod bank;
mod file;
mod payee;
mod title;

pub use bank::normalize_bank;
pub use file::normalize_file;

#[cfg(test)]
mod tests;
