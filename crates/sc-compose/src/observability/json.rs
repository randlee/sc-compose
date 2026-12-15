use serde::Serialize;
use serde_json::Value;

use sc_composer::to_forward_slash;

/// Convert health data into the CLI JSON payload shape.
pub(crate) fn health_json_value<T: Serialize>(value: &T) -> Result<Value, serde_json::Error> {
    let mut value = serde_json::to_value(value)?;
    if let Some(path) = value["active_log_path"].as_str() {
        value["active_log_path"] = Value::String(to_forward_slash(std::path::Path::new(path)));
    }
    if value["query"]["state"] == Value::String("Unavailable".to_owned()) {
        value["query"] = Value::Null;
    }
    Ok(value)
}
