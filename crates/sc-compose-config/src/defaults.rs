//! Existing adapter defaults, evaluated from an injected environment.

use std::path::PathBuf;

use crate::Environment;

pub(crate) const DATA_DIR_ENV: &str = "SC_COMPOSE_DATA_DIR";
pub(crate) const TEMPLATE_DIR_ENV: &str = "SC_COMPOSE_TEMPLATE_DIR";
pub(crate) const LOG_ROOT_ENV: &str = "SC_LOG_ROOT";

pub(crate) fn var(env: &Environment, name: &str) -> Option<std::ffi::OsString> {
    env.vars
        .iter()
        .find(|(key, _)| {
            #[cfg(windows)]
            {
                key.to_str()
                    .is_some_and(|key| key.eq_ignore_ascii_case(name))
            }
            #[cfg(not(windows))]
            {
                key == std::ffi::OsStr::new(name)
            }
        })
        .map(|(_, value)| value.clone())
}

pub(crate) fn templates(env: &Environment) -> PathBuf {
    #[cfg(target_os = "windows")]
    let data = var(env, "APPDATA")
        .or_else(|| var(env, "LOCALAPPDATA"))
        .map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let data = env
        .home
        .as_ref()
        .map(|home| home.join("Library").join("Application Support"));
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let data = var(env, "XDG_DATA_HOME").map(PathBuf::from).or_else(|| {
        env.home
            .as_ref()
            .map(|home| home.join(".local").join("share"))
    });
    data.unwrap_or_else(|| env.current_dir.clone())
        .join("sc-compose")
        .join("templates")
}

pub(crate) fn data(env: &Environment) -> PathBuf {
    env.exe_dir
        .as_ref()
        .unwrap_or(&env.current_dir)
        .join("..")
        .join("share")
        .join("sc-compose")
}

pub(crate) fn log(env: &Environment) -> PathBuf {
    env.current_dir.join(".sc-compose")
}
