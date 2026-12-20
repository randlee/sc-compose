//! Configuration warning code rows.

sc_error::error_codes! {
    classes { NOTICE }
    WARN_CONFIG_FILE_UNPARSABLE as warn_config_file_unparsable(detail) => NOTICE, Warning, "{detail}", "";
    WARN_CONFIG_FILE_UNREADABLE as warn_config_file_unreadable(detail) => NOTICE, Warning, "{detail}", "";
    WARN_CONFIG_UNKNOWN_KEY as warn_config_unknown_key(detail) => NOTICE, Warning, "{detail}", "";
    WARN_CONFIG_ROOT_MISSING as warn_config_root_missing(detail) => NOTICE, Warning, "{detail}", "";
    WARN_CONFIG_ROOT_NOT_FOLDER as warn_config_root_not_folder(detail) => NOTICE, Warning, "{detail}", "";
    WARN_CONFIG_INVALID_VALUE as warn_config_invalid_value(detail) => NOTICE, Warning, "{detail}", "";
}
