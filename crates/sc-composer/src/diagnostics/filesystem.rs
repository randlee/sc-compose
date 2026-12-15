use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FilesystemErrorClass {
    InvalidData,
    PermissionDenied,
    IsADirectory,
    FilesystemLoop,
    NotFound,
}

#[derive(Clone, Copy)]
pub(crate) enum FilesystemOperation {
    IncludeRead,
    IncludePath,
    ResolvePath,
}

pub(crate) fn filesystem_failure(
    path: &Path,
    error: &std::io::Error,
    operation: FilesystemOperation,
) -> (crate::DiagnosticCode, String) {
    let class = classify_filesystem_error(path, error);
    (
        filesystem_error_code(class, operation),
        filesystem_error_message(path, class, operation),
    )
}

const fn filesystem_error_code(
    class: FilesystemErrorClass,
    operation: FilesystemOperation,
) -> crate::DiagnosticCode {
    use crate::DiagnosticCode as Code;
    match (class, operation) {
        (FilesystemErrorClass::PermissionDenied, _) => Code::ErrIncludePermissionDenied,
        (FilesystemErrorClass::FilesystemLoop, _) => Code::ErrIncludeFilesystemLoop,
        (FilesystemErrorClass::InvalidData, FilesystemOperation::IncludeRead) => {
            Code::ErrConfigRead
        }
        (
            FilesystemErrorClass::IsADirectory,
            FilesystemOperation::IncludeRead | FilesystemOperation::IncludePath,
        ) => Code::ErrIncludeIsADirectory,
        (_, FilesystemOperation::ResolvePath) => Code::ErrResolveNotFound,
        _ => Code::ErrIncludeNotFound,
    }
}

fn filesystem_error_message(
    path: &Path,
    class: FilesystemErrorClass,
    operation: FilesystemOperation,
) -> String {
    use FilesystemErrorClass as Class;
    use FilesystemOperation as Op;
    let label = match (class, operation) {
        (Class::InvalidData, Op::IncludeRead) => "template file is not valid UTF-8",
        (Class::PermissionDenied, Op::IncludeRead) => "permission denied reading include file",
        (Class::PermissionDenied, Op::IncludePath) => "permission denied resolving include",
        (Class::PermissionDenied, Op::ResolvePath) => "permission denied reading template path",
        (Class::FilesystemLoop, Op::IncludeRead) => "include target is a filesystem symlink loop",
        (Class::FilesystemLoop, Op::IncludePath) => "include path is a filesystem symlink loop",
        (Class::FilesystemLoop, Op::ResolvePath) => "template path is a filesystem symlink loop",
        (Class::IsADirectory, Op::IncludeRead | Op::IncludePath) => {
            "include target is a directory, not a file"
        }
        (_, Op::ResolvePath) => "template path not found",
        _ => "include file not found",
    };
    format!(
        "{label}: {}",
        crate::path_utils::display_path(path).display()
    )
}

fn classify_filesystem_error(path: &Path, error: &std::io::Error) -> FilesystemErrorClass {
    if path.is_dir() {
        return FilesystemErrorClass::IsADirectory;
    }

    match error.kind() {
        std::io::ErrorKind::InvalidData => FilesystemErrorClass::InvalidData,
        std::io::ErrorKind::PermissionDenied => FilesystemErrorClass::PermissionDenied,
        std::io::ErrorKind::IsADirectory => FilesystemErrorClass::IsADirectory,
        _ if is_filesystem_loop(error) => FilesystemErrorClass::FilesystemLoop,
        _ => FilesystemErrorClass::NotFound,
    }
}

fn is_filesystem_loop(error: &std::io::Error) -> bool {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        error.raw_os_error() == Some(40)
    }

    #[cfg(any(
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "ios",
        target_os = "macos",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    {
        error.raw_os_error() == Some(62)
    }

    #[cfg(windows)]
    {
        matches!(error.raw_os_error(), Some(1142 | 1921))
    }

    #[cfg(not(any(
        target_os = "android",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "ios",
        target_os = "linux",
        target_os = "macos",
        target_os = "netbsd",
        target_os = "openbsd",
        target_os = "windows"
    )))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{FilesystemErrorClass, classify_filesystem_error};
    use crate::fs_fixture::temp_root;

    #[test]
    fn classifies_stable_io_error_categories() {
        let directory = temp_root("filesystem-error-class");
        let missing = directory.join("missing");
        assert_eq!(
            classify_filesystem_error(
                &missing,
                &std::io::Error::from(std::io::ErrorKind::InvalidData)
            ),
            FilesystemErrorClass::InvalidData
        );
        assert_eq!(
            classify_filesystem_error(
                &missing,
                &std::io::Error::from(std::io::ErrorKind::PermissionDenied)
            ),
            FilesystemErrorClass::PermissionDenied
        );
        assert_eq!(
            classify_filesystem_error(
                &missing,
                &std::io::Error::from(std::io::ErrorKind::NotFound)
            ),
            FilesystemErrorClass::NotFound
        );
        assert_eq!(
            classify_filesystem_error(
                &missing,
                &std::io::Error::from(std::io::ErrorKind::IsADirectory)
            ),
            FilesystemErrorClass::IsADirectory
        );
    }

    #[test]
    fn existing_directory_wins_over_error_kind() {
        let path = std::env::temp_dir();
        assert_eq!(
            classify_filesystem_error(&path, &std::io::Error::from(std::io::ErrorKind::NotFound)),
            FilesystemErrorClass::IsADirectory
        );
    }
}
