use std::path::{Path, PathBuf};

/// Normalize a path string to forward slashes for stable JSON and diagnostics.
#[must_use]
pub fn to_forward_slash(path: &Path) -> String {
    let path = path.to_string_lossy();
    let verbatim_prefix: String = ['\\', '\\', '?', '\\'].iter().collect();
    let path = path.strip_prefix(&verbatim_prefix).unwrap_or(&path);
    path.replace('\\', "/")
}

/// Plan an output path using an explicit path or the caller's profile id.
#[must_use]
pub fn derived_output_path(
    request: &crate::ComposeRequest,
    explicit: Option<&Path>,
    id: &str,
) -> PathBuf {
    if let Some(path) = explicit {
        return path.to_path_buf();
    }
    match &request.mode {
        crate::ComposeMode::File { template_path } => strip_j2_suffix(template_path),
        crate::ComposeMode::Profile { name, .. } => request
            .root
            .as_path()
            .join(".prompts")
            .join(format!("{name}-{id}.md")),
    }
}

fn strip_j2_suffix(path: &Path) -> PathBuf {
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return path.to_path_buf();
    };
    let Some(stripped) = file_name.strip_suffix(".j2") else {
        return path.to_path_buf();
    };

    let mut rebuilt = path.to_path_buf();
    rebuilt.set_file_name(stripped);
    rebuilt
}
