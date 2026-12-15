use std::path::{Path, PathBuf};

pub(crate) use sc_composer::{to_forward_slash, to_forward_slash_all};

#[derive(Debug, thiserror::Error)]
#[error("failed to write {}", path.display())]
pub(crate) struct WriteError {
    pub(crate) path: PathBuf,
    #[source]
    pub(crate) source: std::io::Error,
}

pub(crate) fn create_parent(path: &Path) -> Result<(), WriteError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| WriteError {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    Ok(())
}

pub(crate) fn write_creating_parent(path: &Path, bytes: &[u8]) -> Result<(), WriteError> {
    create_parent(path)?;
    std::fs::write(path, bytes).map_err(|source| WriteError {
        path: path.to_path_buf(),
        source,
    })
}

pub(crate) fn serialize_path<T: AsRef<Path>, S: serde::Serializer>(
    path: &T,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&to_forward_slash(path.as_ref()))
}

pub(crate) fn serialize_opt_path<T: std::borrow::Borrow<Option<PathBuf>>, S: serde::Serializer>(
    path: &T,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match path.borrow() {
        Some(path) => serializer.serialize_some(&to_forward_slash(path)),
        None => serializer.serialize_none(),
    }
}

pub(crate) fn serialize_paths<S>(paths: &[PathBuf], serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.collect_seq(to_forward_slash_all(paths))
}

pub(crate) fn slug(input: &str, replacement: char) -> String {
    input
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch
            } else {
                replacement
            }
        })
        .collect()
}

pub(crate) fn is_normalized_relative_path(path: &Path) -> bool {
    normalize_relative_path(path).is_ok()
}

pub(crate) fn normalize_relative_path(path: &Path) -> Result<PathBuf, String> {
    if path.as_os_str().is_empty() {
        return Err("path must not be empty".to_owned());
    }
    if path.is_absolute() {
        return Err("path must be relative".to_owned());
    }

    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::Normal(value) => normalized.push(value),
            std::path::Component::CurDir => {
                return Err("path must not contain '.' segments".to_owned());
            }
            std::path::Component::ParentDir => {
                return Err("path must not contain '..' segments".to_owned());
            }
            std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                return Err("path must be relative".to_owned());
            }
        }
    }

    if normalized.as_os_str().is_empty() {
        return Err("path must not be empty".to_owned());
    }

    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{is_normalized_relative_path, normalize_relative_path, serialize_path};

    #[test]
    fn normalized_relative_path_contract_covers_boundary_forms() {
        let normalized = Path::new("reports/latest/smoke/index.html");
        assert!(is_normalized_relative_path(normalized));
        assert_eq!(normalize_relative_path(normalized), Ok(normalized.into()));

        let absolute = std::env::current_dir().expect("current directory");
        for (path, expected) in [
            (PathBuf::new(), "path must not be empty"),
            (absolute, "path must be relative"),
            (
                PathBuf::from("../escape.html"),
                "path must not contain '..' segments",
            ),
            (
                PathBuf::from("./index.html"),
                "path must not contain '.' segments",
            ),
        ] {
            assert!(!is_normalized_relative_path(&path));
            assert_eq!(normalize_relative_path(&path), Err(expected.to_owned()));
        }
    }

    #[test]
    fn native_embedded_separators_are_normalized_relative_paths() {
        let path = PathBuf::from(format!(
            "reports{}latest{}smoke{}index.html",
            std::path::MAIN_SEPARATOR,
            std::path::MAIN_SEPARATOR,
            std::path::MAIN_SEPARATOR,
        ));

        assert!(is_normalized_relative_path(&path));
        assert_eq!(normalize_relative_path(&path), Ok(path));
    }

    #[test]
    fn path_serialization_normalizes_platform_separators_to_forward_slashes() {
        #[derive(serde::Serialize)]
        struct PathPayload {
            #[serde(serialize_with = "serialize_path")]
            path: PathBuf,
        }

        let value = serde_json::to_value(PathPayload {
            path: PathBuf::from(r"reports\latest\smoke\index.html"),
        })
        .expect("serialize path");

        assert_eq!(value["path"], "reports/latest/smoke/index.html");
    }
}
