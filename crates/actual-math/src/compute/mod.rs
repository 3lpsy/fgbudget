mod amount;
mod budget;
mod month;
mod plan;

pub use amount::MAX_AMOUNT;
pub use budget::compute;

#[cfg(test)]
mod tests;
