//! Configuration warning code rows.

sc_error::error_codes! {
    classes { NOTICE = "A non-fatal notice; the operation continued." }
    WARN_CONFIG_FILE_UNPARSABLE as warn_config_file_unparsable(detail: "text" = "The file path, line and column, and the parse error.") => NOTICE, Warning, "{detail}", "Fix the syntax of the file at the reported position.", description = "A configuration file could not be parsed and was skipped. Fix its syntax at the reported line and column.";
    WARN_CONFIG_FILE_UNREADABLE as warn_config_file_unreadable(detail: "text" = "The file path and the read error.") => NOTICE, Warning, "{detail}", "Check the permissions of the file.", description = "A configuration file exists but could not be read and was skipped. Check its permissions.";
    WARN_CONFIG_UNKNOWN_KEY as warn_config_unknown_key(detail: "text" = "The unsupported key and the setting source it came from.") => NOTICE, Warning, "{detail}", "Remove or correct the key.", description = "A configuration file or environment variable names a key sc-compose does not support, and it is ignored. Remove or correct the key.";
    WARN_CONFIG_ROOT_MISSING as warn_config_root_missing(detail: "text" = "The root name, its path and the setting source.") => NOTICE, Warning, "{detail}", "Create the directory or remove the root.", description = "An allowed root names a directory that does not exist. Create the directory or remove the root.";
    WARN_CONFIG_ROOT_NOT_FOLDER as warn_config_root_not_folder(detail: "text" = "The root name, its path and the setting source.") => NOTICE, Warning, "{detail}", "Point the root at a directory.", description = "An allowed root names a path that is not a directory. Point the root at a directory.";
    WARN_CONFIG_INVALID_VALUE as warn_config_invalid_value(detail: "text" = "The key, the setting source and why the value is invalid.") => NOTICE, Warning, "{detail}", "Correct the value.", description = "A configuration value has the wrong type or form and is ignored. Correct the value.";
}
