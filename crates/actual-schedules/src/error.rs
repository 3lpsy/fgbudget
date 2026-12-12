/// Why a schedule's rule could not be read or written.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ScheduleError {
    #[error("the rule's conditions are not a JSON array")]
    Conditions,
    #[error("the schedule's date is not one a client writes")]
    Date,
    #[error("the schedule's amount is not a whole number")]
    Amount,
}
