use std::path::Path;

/// A report operation failure carrying its shared code, source and details.
pub type ReportsError = sc_error::Error;

pub(crate) fn config_parse(path: &Path, message: impl std::fmt::Display) -> ReportsError {
    sc_composer::codes::err_config_parse(message).with_field("path", path)
}

pub(crate) fn parse_file<'a, E: Into<Box<dyn std::error::Error + Send + Sync>>>(
    path: &'a std::path::Path,
    template: &'static str,
) -> impl Fn(E) -> sc_error::Error + 'a {
    move |source| {
        config_parse(path, sc_error::fill(template, &[&path.display()])).with_source(source)
    }
}

pub(crate) fn render_write(
    path: &Path,
    context: String,
    source: impl std::error::Error + Send + Sync + 'static,
) -> ReportsError {
    sc_composer::codes::err_render_write(context)
        .with_field("path", path)
        .with_source(source)
}

pub(crate) fn write(path: &Path, source: std::io::Error) -> ReportsError {
    sc_composer::codes::err_render_write(sc_error::fill(
        crate::messages::REPORT_WRITE_FAILED,
        &[&path.display()],
    ))
    .with_field("path", path)
    .with_source(source)
}

pub(crate) fn classify(error: ReportsError, context: &str) -> ReportsError {
    if error.code() == sc_composer::codes::ERR_RENDER_WRITE {
        error
    } else {
        error.clone().with_message(context).with_source(error)
    }
}

#[cfg(test)]
mod tests {
    use super::{classify, write};
    use std::error::Error as _;
    use std::path::Path;

    #[test]
    fn io_constructor_sets_code_and_keeps_whole_source() {
        let error =
            sc_error::Error::io(Path::new("input"), std::io::Error::other("original source"))
                .with_message("controlled context");
        assert_eq!(error.code(), sc_error::standard::ERR_IO);
        assert_eq!(error.class(), sc_error::standard::IO);
        assert_eq!(error.to_string(), "controlled context");
        let source = error.source().expect("whole original source");
        assert!(source.is::<std::io::Error>());
        assert_eq!(source.to_string(), "original source");
    }

    #[test]
    fn write_helper_first_source_is_io() {
        let error = write(
            Path::new("out/report.html"),
            std::io::Error::other("controlled io failure"),
        );
        assert_eq!(error.code(), sc_composer::codes::ERR_RENDER_WRITE);
        assert_eq!(error.class(), sc_composer::codes::RENDER);
        assert_eq!(error.to_string(), "failed to write out/report.html");
        let source = error.source().expect("original I/O source");
        assert!(source.is::<std::io::Error>());
        assert_eq!(
            format!("{error}: {source}")
                .matches("controlled io failure")
                .count(),
            1
        );
    }

    #[test]
    fn classify_preserves_the_declared_code_and_direct_render_write() {
        let direct_write = write(
            Path::new("out/report.html"),
            std::io::Error::other("controlled io failure"),
        );
        assert_eq!(
            classify(direct_write, "outer context").code(),
            sc_composer::codes::ERR_RENDER_WRITE
        );

        let config = sc_error::Error::io(
            Path::new("input"),
            std::io::Error::other("controlled source"),
        )
        .with_message("inner config");
        let classified = classify(config, "outer context");
        assert_eq!(classified.code(), sc_error::standard::ERR_IO);
        assert_eq!(classified.to_string(), "outer context");
    }
}
