use fgbudget_utils::constants::{
    VALIDATION_DATABASE_FIELD, VALIDATION_PANIC_CODE, VALIDATION_REQUEST_FIELD,
    VALIDATION_UNIQUE_CODE,
};
use sea_orm::{DbErr, SqlErr};

use crate::ApiError;

// The driver's message can quote stored values, so it is logged here and never returned.
impl From<DbErr> for ApiError {
    fn from(error: DbErr) -> Self {
        if matches!(error.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))) {
            return Self::new(
                VALIDATION_REQUEST_FIELD,
                VALIDATION_UNIQUE_CODE,
                "A record with these values already exists",
            );
        }
        if matches!(error, DbErr::RecordNotFound(_)) {
            return Self::not_found("Record not found");
        }
        let cause: &(dyn std::error::Error + 'static) = &error;
        tracing::error!(error = cause, "database error");
        Self::new(
            VALIDATION_DATABASE_FIELD,
            VALIDATION_PANIC_CODE,
            "Database error",
        )
    }
}
