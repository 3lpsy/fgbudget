use std::fmt::Debug;

/// The result every journey step returns; the message names what failed.
pub type Outcome<T = ()> = Result<T, String>;

pub fn ensure(condition: bool, failure: &str) -> Outcome {
    if condition {
        Ok(())
    } else {
        Err(failure.to_owned())
    }
}

pub fn same<T: PartialEq + Debug>(actual: T, expected: T, label: &str) -> Outcome {
    if actual == expected {
        Ok(())
    } else {
        Err(format!("{label}: {actual:?} != {expected:?}"))
    }
}
