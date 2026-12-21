//! File output operations for completed compositions.

use crate::messages::{
    FAILED_TO_APPEND, FAILED_TO_INSPECT, FAILED_TO_OPEN, FAILED_TO_PARSE, FAILED_TO_READ_4,
    FAILED_TO_WRITE,
};
use std::error::Error as StdError;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::{
    ComposeResult, Diagnostic, DiagnosticSeverity, OutputFormat, RecoveryHint,
    check_rendered_output,
};

/// Options for persisting or previewing a completed composition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WriteOptions {
    /// Report changes without writing output.
    pub dry_run: bool,
    /// Append a JSON object as one JSON Lines record.
    pub append: bool,
}

/// Result of writing, appending, or previewing composed output.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WriteResult {
    /// File path used for output, when one was supplied.
    pub output_path: Option<PathBuf>,
    /// Number of bytes written, or `None` when previewing or writing to stdout.
    pub bytes_written: Option<usize>,
    /// Whether a dry run would change the selected output file.
    pub would_change: Option<bool>,
    /// Whether the output was appended as a JSON record.
    pub appended: bool,
}

/// A typed failure while writing or appending rendered output.
#[derive(Debug)]
pub struct WriteError {
    diagnostic: Box<Diagnostic>,
    recovery_hints: Vec<RecoveryHint>,
    source: Option<Box<dyn StdError + Send + Sync>>,
}

impl WriteError {
    fn new(
        code: sc_error::Code,
        message: impl Into<String>,
        recovery_hints: Vec<RecoveryHint>,
    ) -> Self {
        Self {
            diagnostic: Box::new(Diagnostic::new(DiagnosticSeverity::Error, code, message)),
            recovery_hints,
            source: None,
        }
    }

    fn with_path(mut self, path: &Path) -> Self {
        self.diagnostic.path = Some(path.to_path_buf());
        self
    }

    fn from_output_check_error(error: crate::OutputCheckError) -> Self {
        let diagnostic = error.diagnostics.first().cloned().unwrap_or_else(|| {
            Diagnostic::new(
                DiagnosticSeverity::Error,
                crate::codes::ERR_RENDER_JSON_MALFORMED,
                error.to_string(),
            )
        });
        Self {
            diagnostic: Box::new(diagnostic),
            recovery_hints: Vec::new(),
            source: None,
        }
        .with_source(error)
    }

    fn with_source(mut self, source: impl StdError + Send + Sync + 'static) -> Self {
        self.source = Some(Box::new(source));
        self
    }

    /// Return the diagnostic for this output failure.
    #[must_use]
    pub const fn diagnostic(&self) -> &Diagnostic {
        &self.diagnostic
    }

    /// Return recovery guidance for this output failure.
    #[must_use]
    pub fn recovery_hints(&self) -> &[RecoveryHint] {
        &self.recovery_hints
    }
}

impl From<WriteError> for sc_error::Error {
    /// The shared error: the diagnostic's code and message, the attached hints, the cause.
    fn from(error: WriteError) -> Self {
        let shared = Self::from_code(error.diagnostic.code, &error.diagnostic.message)
            .with_detail(crate::details::RecoveryHints(error.recovery_hints));
        match error.source {
            Some(source) => shared.with_source(source),
            None => shared,
        }
    }
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.diagnostic.message)
    }
}

impl StdError for WriteError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source
            .as_deref()
            .map(|error| error as &(dyn StdError + 'static))
    }
}

/// Write or preview composed text at an optional path.
///
/// When `append` is true, `output` is the JSON-lines destination. When
/// `output` is absent, no file is written; callers may emit the text to stdout.
/// A dry run compares the rendered bytes with the selected output path without
/// changing that file.
///
/// # Errors
/// Returns a typed error when the output cannot be inspected, written, or
/// appended as a valid JSON object record.
pub fn write_composed(
    result: &ComposeResult,
    output: Option<&Path>,
    options: WriteOptions,
) -> Result<WriteResult, WriteError> {
    let WriteOptions { dry_run, append } = options;
    if append && output.is_none() {
        return Err(WriteError::new(
            crate::codes::ERR_RENDER_WRITE,
            "--append requires an output path",
            Vec::new(),
        ));
    }

    let template_path = &result.resolve_result.resolved_path;
    let checked = crate::check_rendered_output(
        OutputFormat::from_template_path(template_path),
        template_path,
        &result.rendered_text,
    )
    .map_err(WriteError::from_output_check_error)?;
    let rendered_text = checked.body();

    let would_change = if dry_run {
        output
            .map(|path| render_would_change(path, rendered_text))
            .transpose()?
    } else {
        None
    };
    let bytes_written = if dry_run {
        None
    } else if let Some(output) = output {
        let bytes = if append {
            append_json_record(output, template_path, rendered_text)?
        } else {
            write_output(rendered_text, output)?
        };
        Some(bytes)
    } else {
        None
    };

    Ok(WriteResult {
        output_path: output.map(Path::to_path_buf),
        bytes_written,
        would_change,
        appended: append && !dry_run,
    })
}

fn write_output(rendered: &str, output: &Path) -> Result<usize, WriteError> {
    fs::write(output, rendered)
        .map_err(|error| io_error(sc_error::fill(FAILED_TO_WRITE, &[&output.display()]), error))?;
    Ok(rendered.len())
}

fn append_json_record(
    output: &Path,
    template_path: &Path,
    rendered: &str,
) -> Result<usize, WriteError> {
    append_json_record_with_lock(output, template_path, rendered, File::lock)
}

fn append_json_record_with_lock(
    output: &Path,
    template_path: &Path,
    rendered: &str,
    lock: impl FnOnce(&File) -> std::io::Result<()>,
) -> Result<usize, WriteError> {
    const ACCESS_APPEND_TARGET: &str = "failed to access append target";
    let line = render_json_record(template_path, rendered)?;
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(output)
        .map_err(|error| io_error(sc_error::fill(FAILED_TO_OPEN, &[&output.display()]), error))?;
    lock(&file).map_err(|error| io_error("failed to lock append target".to_owned(), error))?;
    let original_len = file
        .metadata()
        .map_err(|error| {
            io_error(
                sc_error::fill(FAILED_TO_INSPECT, &[&output.display()]),
                error,
            )
        })?
        .len();
    if original_len > 0 {
        file.seek(SeekFrom::End(-1))
            .map_err(|error| io_error(ACCESS_APPEND_TARGET.to_owned(), error))?;
        let mut tail = [0];
        file.read_exact(&mut tail)
            .map_err(|error| io_error(ACCESS_APPEND_TARGET.to_owned(), error))?;
        if tail[0] != b'\n' {
            return Err(WriteError::new(
                crate::codes::ERR_RENDER_APPEND_NO_FINAL_NEWLINE,
                crate::codes::ERR_RENDER_APPEND_NO_FINAL_NEWLINE.message(),
                RecoveryHint::inspect_path(output).into_iter().collect(),
            )
            .with_path(output));
        }
    }
    file.seek(SeekFrom::End(0))
        .map_err(|error| io_error(ACCESS_APPEND_TARGET.to_owned(), error))?;
    if let Err(error) = file.write_all(line.as_bytes()).and_then(|()| file.flush()) {
        let rollback = file.set_len(original_len);
        return Err(append_failure(output, error, rollback));
    }
    Ok(line.len())
}

fn render_json_record(template_path: &Path, rendered: &str) -> Result<String, WriteError> {
    let checked = check_rendered_output(OutputFormat::Json, template_path, rendered)
        .map_err(WriteError::from_output_check_error)?;
    if !checked.body().trim_start().starts_with('{') {
        return Err(WriteError::new(
            crate::codes::ERR_RENDER_APPEND_NOT_OBJECT,
            crate::codes::ERR_RENDER_APPEND_NOT_OBJECT.message(),
            Vec::new(),
        ));
    }
    let object: std::collections::BTreeMap<String, Box<serde_json::value::RawValue>> =
        serde_json::from_str(checked.body()).map_err(|error| {
            WriteError::new(
                crate::codes::ERR_RENDER_JSON_MALFORMED,
                sc_error::fill(
                    FAILED_TO_PARSE,
                    &[&crate::path_utils::display_path(template_path).display()],
                ),
                Vec::new(),
            )
            .with_source(error)
        })?;
    let mut line = serde_json::to_string(&object)
        .map_err(|error| io_error("failed to serialize JSON record".to_owned(), error))?;
    compact_json_whitespace(&mut line);
    line.push('\n');
    Ok(line)
}

fn append_failure(
    output: &Path,
    error: std::io::Error,
    rollback: std::io::Result<()>,
) -> WriteError {
    match rollback {
        Ok(()) => io_error(
            "failed to append JSON record; restored append target".to_owned(),
            error,
        ),
        Err(rollback_error) => WriteError::new(
            crate::codes::ERR_RENDER_WRITE,
            sc_error::fill(
                FAILED_TO_APPEND,
                &[
                    &rollback_error,
                    &crate::escape_human_text(&output.display().to_string()),
                ],
            ),
            RecoveryHint::inspect_path(output).into_iter().collect(),
        )
        .with_path(output)
        .with_source(error),
    }
}

fn compact_json_whitespace(json: &mut String) {
    let mut in_string = false;
    let mut escaped = false;
    json.retain(|character| {
        if in_string {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                in_string = false;
            }
            true
        } else if character == '"' {
            in_string = true;
            true
        } else {
            !matches!(character, ' ' | '\t' | '\r' | '\n')
        }
    });
}

fn render_would_change(output: &Path, rendered: &str) -> Result<bool, WriteError> {
    match fs::read(output) {
        Ok(existing) => Ok(existing != rendered.as_bytes()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(io_error(
            sc_error::fill(FAILED_TO_READ_4, &[&output.display()]),
            error,
        )),
    }
}

fn io_error(message: String, source: impl StdError + Send + Sync + 'static) -> WriteError {
    WriteError::new(crate::codes::ERR_RENDER_WRITE, message, Vec::new()).with_source(source)
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;
    use std::io::{Error, ErrorKind};
    use std::path::{Path, PathBuf};

    use super::{append_failure, write_composed};
    use crate::fs_fixture::{TempRoot, temp_root};
    use crate::{ComposeResult, ResolveResult};

    fn temp_output(name: &str) -> (TempRoot, PathBuf) {
        let root = temp_root("write-output");
        let output = root.join(name);
        (root, output)
    }

    fn result(rendered_text: &str, template_path: &str) -> ComposeResult {
        ComposeResult {
            rendered_text: rendered_text.to_owned(),
            resolve_result: ResolveResult {
                resolved_path: PathBuf::from(template_path),
                ..ResolveResult::default()
            },
            ..ComposeResult::default()
        }
    }

    #[test]
    fn append_waits_for_held_lock_then_appends_whole_record() {
        let directory = crate::fs_fixture::temp_root("append-lock");
        let output = directory.join("records.jsonl");
        let previous = "{\"old\":true}\n";
        std::fs::write(&output, previous).unwrap();
        let owner = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&output)
            .unwrap();
        owner.lock().unwrap();
        let mut contended = false;
        let count = super::append_json_record_with_lock(
            &output,
            Path::new("record.json.j2"),
            "{\"id\":1}",
            |file| {
                assert!(matches!(
                    file.try_lock(),
                    Err(std::fs::TryLockError::WouldBlock)
                ));
                let mut locked = &owner;
                std::io::Seek::rewind(&mut locked).unwrap();
                let mut unchanged = String::new();
                std::io::Read::read_to_string(&mut locked, &mut unchanged).unwrap();
                assert_eq!(unchanged, previous);
                contended = true;
                owner.unlock().unwrap();
                file.lock()
            },
        )
        .unwrap();
        assert!(contended);
        assert_eq!(count, b"{\"id\":1}\n".len());
        assert_eq!(
            std::fs::read_to_string(output).unwrap(),
            "{\"old\":true}\n{\"id\":1}\n"
        );
    }

    #[test]
    fn append_validation_retains_the_output_check_source() {
        let error =
            super::render_json_record(Path::new("record.json.j2"), "{invalid}").unwrap_err();
        assert!(error.source().unwrap().is::<crate::OutputCheckError>());
    }

    #[test]
    fn write_context_does_not_repeat_the_io_cause() {
        let (_root, output) = temp_output("missing/record.txt");
        let error = super::write_output("record", &output).unwrap_err();
        let cause = error.source().unwrap().to_string();
        assert!(!error.to_string().contains(&cause));
        assert!(error.to_string().contains("record.txt"));
    }

    #[test]
    fn rollback_path_escapes_bidi_and_format_characters() {
        let error = append_failure(
            Path::new("records\u{202e}\u{200b}\u{feff}.jsonl"),
            Error::other("append failed"),
            Err(Error::other("rollback failed")),
        );
        let message = &error.diagnostic().message;
        for escape in ["\\u{202E}", "\\u{200B}", "\\u{FEFF}"] {
            assert!(message.contains(escape), "{message}");
        }
        assert!(!message.contains(['\u{202e}', '\u{200b}', '\u{feff}']));
    }

    #[test]
    fn dry_run_reports_file_change_without_writing() {
        let (_root, output) = temp_output("rendered.json");
        let result = result("{\"ready\": true}", "template.json.j2");

        let written = write_composed(
            &result,
            Some(&output),
            crate::WriteOptions {
                dry_run: true,
                append: false,
            },
        )
        .unwrap();

        assert_eq!(written.would_change, Some(true));
        assert_eq!(written.bytes_written, None);
        assert!(!output.exists());
    }

    #[test]
    fn append_writes_a_compact_json_line_and_reports_actual_bytes() {
        let (_root, output) = temp_output("records.jsonl");
        std::fs::write(&output, "{\"old\":1}\n").unwrap();
        let result = result("{ \"text\": \"a  b\", \"count\": 2 }", "template.json.j2");

        let written = write_composed(
            &result,
            Some(&output),
            crate::WriteOptions {
                dry_run: false,
                append: true,
            },
        )
        .unwrap();

        assert_eq!(
            std::fs::read_to_string(&output).unwrap(),
            "{\"old\":1}\n{\"count\":2,\"text\":\"a  b\"}\n"
        );
        assert_eq!(written.bytes_written, Some(26));
        assert!(written.appended);
    }

    #[test]
    fn append_rejects_non_object_and_preserves_existing_contents() {
        let (_root, output) = temp_output("records.jsonl");
        std::fs::write(&output, "{\"old\":1}\n").unwrap();
        let result = result("[1, 2]", "template.json.j2");

        let error = write_composed(
            &result,
            Some(&output),
            crate::WriteOptions {
                dry_run: false,
                append: true,
            },
        )
        .unwrap_err();

        assert_eq!(
            error.diagnostic().code,
            crate::codes::ERR_RENDER_APPEND_NOT_OBJECT
        );
        assert_eq!(std::fs::read_to_string(&output).unwrap(), "{\"old\":1}\n");
        assert_eq!(error.diagnostic().path, None);
        assert!(error.recovery_hints().is_empty());
    }

    #[test]
    fn write_rejects_malformed_json_before_creating_output() {
        let (_root, output) = temp_output("malformed.json");
        let result = result("{\"value\":1,}", "template.json.j2");

        let error = write_composed(
            &result,
            Some(&output),
            crate::WriteOptions {
                dry_run: false,
                append: false,
            },
        )
        .unwrap_err();

        assert_eq!(
            error.diagnostic().code,
            crate::codes::ERR_RENDER_JSON_MALFORMED
        );
        assert_eq!(
            error.diagnostic().path.as_deref(),
            Some(Path::new("template.json.j2"))
        );
        assert!(!output.exists());
    }

    #[test]
    fn an_empty_path_gets_no_inspect_path_hint() {
        assert!(crate::RecoveryHint::inspect_path(std::path::Path::new("")).is_none());
        assert!(crate::RecoveryHint::inspect_path(std::path::Path::new("out.jsonl")).is_some());
    }

    #[test]
    fn append_rejects_missing_final_newline_with_path_hint() {
        let (_root, output) = temp_output("records.jsonl");
        std::fs::write(&output, "{\"old\":1}").unwrap();
        let result = result("{\"new\":2}", "template.json.j2");

        let error = write_composed(
            &result,
            Some(&output),
            crate::WriteOptions {
                dry_run: false,
                append: true,
            },
        )
        .unwrap_err();

        assert_eq!(
            error.diagnostic().code,
            crate::codes::ERR_RENDER_APPEND_NO_FINAL_NEWLINE
        );
        assert_eq!(error.diagnostic().path.as_deref(), Some(output.as_path()));
        assert_eq!(
            error.recovery_hints(),
            &[crate::RecoveryHint::new(
                crate::RecoveryHintKind::InspectPath {
                    path: output.clone()
                }
            )]
        );
        // The emitted hints: the path the site knows, then the catalog hint, each once.
        let emitted: Vec<String> = crate::hints(&sc_error::Error::from(error))
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(
            emitted,
            [
                format!("inspect path: {}", output.display()),
                crate::codes::ERR_RENDER_APPEND_NO_FINAL_NEWLINE
                    .hint()
                    .to_owned(),
            ]
        );
        assert_eq!(std::fs::read_to_string(&output).unwrap(), "{\"old\":1}");
    }

    #[test]
    fn failed_rollback_names_and_escapes_target_in_diagnostic() {
        let output = PathBuf::from("out/rec\u{1b}[2Jords.jsonl");
        let error = append_failure(
            &output,
            Error::new(ErrorKind::StorageFull, "disk full"),
            Err(Error::other("truncate failed")),
        );

        assert_eq!(error.diagnostic().code, crate::codes::ERR_RENDER_WRITE);
        assert_eq!(error.diagnostic().path.as_ref(), Some(&output));
        assert!(
            error
                .diagnostic()
                .message
                .contains("out/rec\\u{001B}[2Jords.jsonl")
        );
        assert!(matches!(
            &error.recovery_hints()[0].kind,
            crate::RecoveryHintKind::InspectPath { .. }
        ));
        assert_eq!(
            error
                .source()
                .and_then(|source| source.downcast_ref::<Error>())
                .unwrap()
                .kind(),
            ErrorKind::StorageFull
        );
    }

    #[test]
    fn failed_rollback_diagnostic_json_and_display_escape_the_target() {
        let path = Path::new("out/rec\u{1b}[2J\u{202e}ords.jsonl");
        let error = append_failure(
            path,
            Error::other("append failed"),
            Err(Error::other("truncate failed")),
        );
        let diagnostic = serde_json::to_value(error.diagnostic()).unwrap();
        assert_eq!(diagnostic["code"], "ERR_RENDER_WRITE");
        assert_eq!(diagnostic["path"], serde_json::json!(path));
        let human = error.to_string();
        assert!(!human.chars().any(char::is_control));
        assert!(!human.contains('\u{202e}'));
        assert!(
            human.contains("append target out/rec\\u{001B}[2J\\u{202E}ords.jsonl"),
            "{human}"
        );
    }

    #[test]
    fn restored_target_needs_no_recovery_hint() {
        let error = append_failure(
            Path::new("out/records.jsonl"),
            Error::other("append failed"),
            Ok(()),
        );
        assert_eq!(error.diagnostic().code, crate::codes::ERR_RENDER_WRITE);
        assert!(error.recovery_hints().is_empty());
        assert!(error.to_string().contains("restored append target"));
        assert!(error.source().unwrap().is::<Error>());
    }

    #[test]
    fn dry_run_detects_missing_same_and_different_files() {
        let (_root, output) = temp_output("rendered.txt");
        let composed = result("body", "template.txt.j2");

        assert_eq!(
            write_composed(
                &composed,
                Some(&output),
                crate::WriteOptions {
                    dry_run: true,
                    append: false
                }
            )
            .unwrap()
            .would_change,
            Some(true)
        );
        std::fs::write(&output, "body").unwrap();
        assert_eq!(
            write_composed(
                &composed,
                Some(&output),
                crate::WriteOptions {
                    dry_run: true,
                    append: false
                }
            )
            .unwrap()
            .would_change,
            Some(false)
        );
        let changed = result("other", "template.txt.j2");
        assert_eq!(
            write_composed(
                &changed,
                Some(&output),
                crate::WriteOptions {
                    dry_run: true,
                    append: false
                }
            )
            .unwrap()
            .would_change,
            Some(true)
        );
    }

    #[test]
    fn dry_run_surfaces_read_errors_and_preserves_io_source() {
        let (_root, output) = temp_output("directory");
        std::fs::create_dir(&output).unwrap();
        let composed = result("body", "template.txt.j2");

        let expected = std::fs::read(&output).unwrap_err();
        let error = write_composed(
            &composed,
            Some(&output),
            crate::WriteOptions {
                dry_run: true,
                append: false,
            },
        )
        .unwrap_err();

        assert_eq!(error.diagnostic().code, crate::codes::ERR_RENDER_WRITE);
        let source = error.source().unwrap().downcast_ref::<Error>().unwrap();
        assert_eq!(source.kind(), expected.kind());
        assert_eq!(source.raw_os_error(), expected.raw_os_error());
    }
}
