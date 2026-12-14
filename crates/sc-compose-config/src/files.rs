//! Lenient file layers retain sc-config parsing while reporting skipped files.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use sc_config::{ConfigError, FileSource, Layer, LayerSource};
use serde_json::Value;

use crate::ConfigWarning;

pub(crate) struct LenientFile {
    pub path: PathBuf,
    pub display_path: PathBuf,
    pub warnings: Rc<RefCell<Vec<ConfigWarning>>>,
}

impl LayerSource for LenientFile {
    fn load(&self, base: &Value) -> Result<Option<Layer>, ConfigError> {
        match FileSource::new(&self.path).optional().load(base) {
            Ok(layer) => Ok(layer),
            Err(error) => {
                let error = match error {
                    ConfigError::Read { source, .. } => ConfigError::Read {
                        path: self.display_path.clone(),
                        source,
                    },
                    other => other,
                };
                let warning = match error {
                    ConfigError::Parse {
                        line,
                        column,
                        message,
                        ..
                    } => ConfigWarning::FileUnparsable {
                        path: self.display_path.clone(),
                        line,
                        column,
                        message,
                    },
                    other => ConfigWarning::FileUnreadable {
                        path: self.display_path.clone(),
                        message: other.to_string(),
                    },
                };
                self.warnings.borrow_mut().push(warning);
                Ok(None)
            }
        }
    }
}
