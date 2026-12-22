use std::path::PathBuf;
use std::sync::Arc;

use sc_observability::{ConsoleSink, LoggerConfig, SinkRegistration};

use sc_observability::v2::Logger;

use crate::CommandError;
use crate::observability::service_name;

pub(crate) fn build_logger_for_root(
    log_root: PathBuf,
    wants_json: bool,
) -> Result<Logger, CommandError> {
    build_logger_with_config(build_logger_config(log_root), wants_json)
}

pub(super) fn build_logger_with_config(
    config: LoggerConfig,
    wants_json: bool,
) -> Result<Logger, CommandError> {
    let log_root = config.log_root.clone();
    let mut builder = Logger::builder(config).map_err(|error| {
        CommandError::new(sc_error::Error::io(&log_root, std::io::Error::other(error)))
    })?;
    if !wants_json {
        builder.register_sink(SinkRegistration::typed(Arc::new(ConsoleSink::stderr())));
    }
    builder.build().map_err(|error| {
        CommandError::new(sc_error::Error::io(&log_root, std::io::Error::other(error)))
    })
}

pub(super) fn build_logger_config(log_root: PathBuf) -> LoggerConfig {
    let mut config = LoggerConfig::default_for(service_name(), log_root);
    config.enable_console_sink = false;
    config
}
