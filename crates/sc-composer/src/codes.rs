//! The composer's declared error classes and codes (ADR-0029 D2).

sc_error::error_codes! {
    classes { RESOLVE, INCLUDE, VALIDATION, RENDER, CONFIG, EXTRACT, NOTICE }
    ERR_RESOLVE_NOT_FOUND as err_resolve_not_found(detail) => RESOLVE, Error, "{detail}", "";
    ERR_INCLUDE_ESCAPE as err_include_escape(detail) => INCLUDE, Error, "{detail}", "";
    ERR_INCLUDE_NOT_FOUND as err_include_not_found(detail) => INCLUDE, Error, "{detail}", "";
    ERR_INCLUDE_PERMISSION_DENIED as err_include_permission_denied(detail) => INCLUDE, Error, "{detail}", "";
    ERR_INCLUDE_IS_A_DIRECTORY as err_include_is_a_directory(detail) => INCLUDE, Error, "{detail}", "";
    ERR_INCLUDE_FILESYSTEM_LOOP as err_include_filesystem_loop(detail) => INCLUDE, Error, "{detail}", "";
    ERR_INCLUDE_CYCLE as err_include_cycle(path) => INCLUDE, Error, "include cycle detected at {path}", "";
    ERR_INCLUDE_DEPTH as err_include_depth(max_depth) => INCLUDE, Error, "include depth exceeded maximum of {max_depth}", "";
    ERR_INCLUDE_DYNAMIC_UNRESOLVED as err_include_dynamic_unresolved() => INCLUDE, Error,
        "include target is dynamic or malformed; enumerate a static @<path> candidate", "";
    ERR_CONFIG_READ as err_config_read(detail) => CONFIG, Error, "{detail}", "";
}
