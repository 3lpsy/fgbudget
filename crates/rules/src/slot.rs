use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A transaction field as JavaScript sees it: missing, `null` or a value. Upstream's conditions
/// tell the first two apart, so one `Option` cannot stand for both.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Slot<T> {
    #[default]
    Absent,
    Null,
    Value(T),
}

impl<T> Slot<T> {
    pub fn is_absent(&self) -> bool {
        matches!(self, Slot::Absent)
    }

    pub fn value(&self) -> Option<&T> {
        match self {
            Slot::Value(value) => Some(value),
            _ => None,
        }
    }

    pub fn into_option(self) -> Option<T> {
        match self {
            Slot::Value(value) => Some(value),
            _ => None,
        }
    }
}

impl<T> From<Option<T>> for Slot<T> {
    /// A database column: `None` is SQL `NULL`, which is present and null.
    fn from(value: Option<T>) -> Self {
        value.map_or(Slot::Null, Slot::Value)
    }
}

impl Slot<String> {
    /// JavaScript truthiness of a string field: a non-empty value.
    pub fn truthy(&self) -> Option<&str> {
        self.value().map(String::as_str).filter(|s| !s.is_empty())
    }
}

// `Absent` is written by leaving the key out: pair with `skip_serializing_if = "Slot::is_absent"`.
impl<T: Serialize> Serialize for Slot<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Slot::Value(value) => serializer.serialize_some(value),
            _ => serializer.serialize_none(),
        }
    }
}

// A key that is present is `Null` or a value; `#[serde(default)]` supplies `Absent`.
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Slot<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Option::<T>::deserialize(deserializer)?.into())
    }
}
