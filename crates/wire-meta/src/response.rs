use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use validator::{ValidationErrors, ValidationErrorsKind};

use crate::{ApiError, Paginator};

/// Marks a type as a response body. Opt-in, so only intended types leave through the envelope.
pub trait ResponsableData: Serialize + for<'de> Deserialize<'de> {}

impl ResponsableData for () {}
impl<T: ResponsableData> ResponsableData for Vec<T> {}

/// The response envelope. Exactly one of `data` and `errors` is set.
#[derive(Debug, Serialize, Deserialize)]
#[serde(bound = "T: ResponsableData")]
pub struct ResponseData<T: ResponsableData> {
    pub data: Option<T>,
    pub errors: Option<SerializableValidationErrors>,
    pub paginator: Option<Paginator>,
}

impl<T: ResponsableData> ResponseData<T> {
    pub fn from_data(data: T) -> Self {
        Self {
            data: Some(data),
            errors: None,
            paginator: None,
        }
    }

    pub fn from_page(data: T, paginator: Paginator) -> Self {
        Self {
            data: Some(data),
            errors: None,
            paginator: Some(paginator),
        }
    }
}

impl<T: ResponsableData> From<ApiError> for ResponseData<T> {
    fn from(error: ApiError) -> Self {
        Self {
            data: None,
            errors: Some(error.0.into()),
            paginator: None,
        }
    }
}

/// One error on a field: why it failed, and a message a person can read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationErrorField {
    pub code: String,
    pub message: Option<String>,
}

/// `validator::ValidationErrors` as it travels: `field -> [{ code, message }]`. Nested struct and
/// list errors flatten to dotted keys (`field.inner`, `field.0.inner`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SerializableValidationErrors(pub BTreeMap<String, Vec<ValidationErrorField>>);

impl From<ValidationErrors> for SerializableValidationErrors {
    fn from(errors: ValidationErrors) -> Self {
        let mut flat = Self::default();
        flat.extend("", errors);
        flat
    }
}

impl SerializableValidationErrors {
    fn extend(&mut self, prefix: &str, errors: ValidationErrors) {
        for (field, kind) in errors.into_errors() {
            let key = format!("{prefix}{field}");
            match kind {
                ValidationErrorsKind::Field(fields) => {
                    self.0
                        .entry(key)
                        .or_default()
                        .extend(fields.into_iter().map(|error| ValidationErrorField {
                            code: error.code.into_owned(),
                            message: error.message.map(|message| message.into_owned()),
                        }));
                }
                ValidationErrorsKind::Struct(nested) => self.extend(&format!("{key}."), *nested),
                ValidationErrorsKind::List(items) => {
                    for (index, nested) in items {
                        self.extend(&format!("{key}.{index}."), *nested);
                    }
                }
            }
        }
    }
}
