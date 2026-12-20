use std::path::Path;

/// A report operation failure carrying its shared code, source and details.
pub type ReportsError = sc_error::Error;

pub(crate) fn config(
    context: String,
    source: impl Into<Box<dyn std::error::Error + Send + Sync>>,
) -> ReportsError {
    sc_composer::codes::err_config_parse(context).with_source(source)
}

pub(crate) fn render_write(
    context: String,
    source: impl std::error::Error + Send + Sync + 'static,
) -> ReportsError {
    sc_composer::codes::err_render_write(context).with_source(source)
}

pub(crate) fn write(path: &Path, source: std::io::Error) -> ReportsError {
    sc_composer::codes::err_render_write(sc_error::fill(
        crate::messages::REPORT_WRITE_FAILED,
        &[&path.display()],
    ))
    .with_source(source)
}

pub(crate) fn classify(error: ReportsError, context: &str) -> ReportsError {
    if error.code() == Some(sc_composer::codes::ERR_RENDER_WRITE) {
        error
    } else {
        config(context.to_owned(), error)
    }
}

#[cfg(test)]
mod tests {
    use super::{classify, config, write};
    use std::error::Error as _;
    use std::path::Path;

    #[test]
    fn config_helper_sets_code_and_keeps_whole_source() {
        let error = config(
            "controlled context".to_owned(),
            std::io::Error::other("original source"),
        );
        assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
        assert_eq!(error.class(), sc_composer::codes::CONFIG);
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
        assert_eq!(error.code(), Some(sc_composer::codes::ERR_RENDER_WRITE));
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
    fn classify_preserves_only_a_direct_render_write() {
        let direct_write = write(
            Path::new("out/report.html"),
            std::io::Error::other("controlled io failure"),
        );
        assert_eq!(
            classify(direct_write, "outer context").code(),
            Some(sc_composer::codes::ERR_RENDER_WRITE)
        );

        let config = config(
            "inner config".to_owned(),
            std::io::Error::other("controlled source"),
        );
        let classified = classify(config, "outer context");
        assert_eq!(
            classified.code(),
            Some(sc_composer::codes::ERR_CONFIG_PARSE)
        );
        assert_eq!(classified.to_string(), "outer context");
    }
}
