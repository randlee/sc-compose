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
    IncludeResolve,
    TemplateResolve,
    DeployedRead,
}

impl FilesystemErrorClass {
    pub(crate) fn diagnostic(
        self,
        operation: FilesystemOperation,
        noun: &str,
        path: &Path,
    ) -> (super::DiagnosticCode, String) {
        use super::DiagnosticCode::{
            ErrConfigParse, ErrConfigRead, ErrIncludeFilesystemLoop, ErrIncludeIsADirectory,
            ErrIncludeNotFound, ErrIncludePermissionDenied, ErrResolveNotFound,
        };
        use FilesystemOperation::{DeployedRead, IncludeRead, TemplateResolve};
        let (code, phrase) = match (operation, self) {
            (DeployedRead, Self::NotFound) => (ErrResolveNotFound, "not found"),
            (DeployedRead | IncludeRead, Self::InvalidData) => {
                (ErrConfigRead, "is not valid UTF-8 text")
            }
            (DeployedRead, _) => (ErrConfigParse, "could not be read"),
            (_, Self::PermissionDenied) => (ErrIncludePermissionDenied, "permission denied"),
            (_, Self::FilesystemLoop) => (ErrIncludeFilesystemLoop, "is a filesystem symlink loop"),
            (TemplateResolve, _) => (ErrResolveNotFound, "not found"),
            (_, Self::IsADirectory) => (ErrIncludeIsADirectory, "is a directory, not a file"),
            _ => (ErrIncludeNotFound, "not found"),
        };
        (code, format!("{noun} {phrase}: {}", path.display()))
    }
}

pub(crate) fn classify_filesystem_error(
    path: &Path,
    error: &std::io::Error,
) -> FilesystemErrorClass {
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

    #[test]
    fn classifies_stable_io_error_categories() {
        let directory = tempfile::tempdir().unwrap();
        let missing = directory.path().join("missing");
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
    fn filesystem_codes_preserve_operation_specific_contracts() {
        use super::FilesystemOperation;
        use crate::DiagnosticCode;
        let operations = [
            FilesystemOperation::IncludeRead,
            FilesystemOperation::IncludeResolve,
            FilesystemOperation::TemplateResolve,
            FilesystemOperation::DeployedRead,
        ];
        for (class, expected) in [
            (
                FilesystemErrorClass::InvalidData,
                [
                    DiagnosticCode::ErrConfigRead,
                    DiagnosticCode::ErrIncludeNotFound,
                    DiagnosticCode::ErrResolveNotFound,
                    DiagnosticCode::ErrConfigRead,
                ],
            ),
            (
                FilesystemErrorClass::PermissionDenied,
                [
                    DiagnosticCode::ErrIncludePermissionDenied,
                    DiagnosticCode::ErrIncludePermissionDenied,
                    DiagnosticCode::ErrIncludePermissionDenied,
                    DiagnosticCode::ErrConfigParse,
                ],
            ),
            (
                FilesystemErrorClass::IsADirectory,
                [
                    DiagnosticCode::ErrIncludeIsADirectory,
                    DiagnosticCode::ErrIncludeIsADirectory,
                    DiagnosticCode::ErrResolveNotFound,
                    DiagnosticCode::ErrConfigParse,
                ],
            ),
            (
                FilesystemErrorClass::FilesystemLoop,
                [
                    DiagnosticCode::ErrIncludeFilesystemLoop,
                    DiagnosticCode::ErrIncludeFilesystemLoop,
                    DiagnosticCode::ErrIncludeFilesystemLoop,
                    DiagnosticCode::ErrConfigParse,
                ],
            ),
            (
                FilesystemErrorClass::NotFound,
                [
                    DiagnosticCode::ErrIncludeNotFound,
                    DiagnosticCode::ErrIncludeNotFound,
                    DiagnosticCode::ErrResolveNotFound,
                    DiagnosticCode::ErrResolveNotFound,
                ],
            ),
        ] {
            for (operation, expected) in operations.into_iter().zip(expected) {
                let (code, message) =
                    class.diagnostic(operation, "target", std::path::Path::new("file"));
                assert_eq!(code, expected);
                assert!(message.starts_with("target "));
                assert!(message.ends_with(": file"));
            }
        }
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
