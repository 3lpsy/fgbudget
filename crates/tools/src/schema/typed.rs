use super::Value;
use schemars::{JsonSchema, generate::SchemaSettings};
use serde::de::DeserializeOwned;
use serde_json::Value as Json;
use validator::Validate;

pub(crate) const fn typed<T: JsonSchema + DeserializeOwned + Validate>() -> Value {
    Value::Wire {
        schema: schema::<T>,
        accepts: is_accepted::<T>,
    }
}

fn schema<T: JsonSchema>() -> Json {
    let mut settings = SchemaSettings::draft2020_12();
    settings.inline_subschemas = true;
    let schema = settings.into_generator().into_root_schema_for::<T>();
    let mut value = Json::from(schema);
    if let Some(map) = value.as_object_mut() {
        map.remove("$schema");
        map.remove("title");
    }
    value
}
fn is_accepted<T: DeserializeOwned + Validate>(body: &Json) -> bool {
    serde_json::from_value::<T>(body.clone()).is_ok_and(|value| value.validate().is_ok())
}
