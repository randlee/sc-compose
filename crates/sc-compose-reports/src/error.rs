use crate::path_utils::WriteError;

/// A report operation failure carrying its shared code, source and details.
pub type ReportsError = sc_error::Error;

pub(crate) fn config(
    context: String,
    source: impl std::error::Error + Send + Sync + 'static,
) -> ReportsError {
    sc_composer::codes::err_config_parse(context).with_source(source)
}

pub(crate) fn render_write(
    context: String,
    source: impl std::error::Error + Send + Sync + 'static,
) -> ReportsError {
    sc_composer::codes::err_render_write(context).with_source(source)
}

pub(crate) fn write(error: WriteError) -> ReportsError {
    let text = error.to_string();
    sc_composer::codes::err_render_write(text).with_source(error.source)
}

#[cfg(test)]
mod tests {
    use super::{config, write};
    use std::error::Error as _;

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
        let original = crate::path_utils::WriteError {
            path: "out/report.html".into(),
            source: std::io::Error::other("controlled io failure"),
        };
        let expected = original.to_string();
        let error = write(original);
        assert_eq!(error.code(), Some(sc_composer::codes::ERR_RENDER_WRITE));
        assert_eq!(error.class(), sc_composer::codes::RENDER);
        assert_eq!(error.to_string(), expected);
        let source = error.source().expect("original I/O source");
        assert!(source.is::<std::io::Error>());
        assert_eq!(
            format!("{error}: {source}")
                .matches("controlled io failure")
                .count(),
            1
        );
    }
}
