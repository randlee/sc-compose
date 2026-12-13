use sc_observability::LoggingHealthReport;
use serde_json::Value;

use crate::path_utils::to_forward_slash;

/// Convert `LoggingHealthReport` into the CLI JSON payload shape.
pub(crate) fn health_json_value(health: &LoggingHealthReport) -> Result<Value, serde_json::Error> {
    let mut value = serde_json::to_value(health)?;
    value["active_log_path"] = Value::String(to_forward_slash(&health.active_log_path));
    if value["query"]["state"] == Value::String("Unavailable".to_owned()) {
        value["query"] = Value::Null;
    }
    Ok(value)
}
