//! Every message template renders the text its former `format!` produced.

#[cfg(test)]
mod tests {
    use std::fmt::Display;

    use crate::messages as m;

    /// `(template, sample arguments, text the former format! produced)`.
    #[rustfmt::skip]
    const ROWS: &[(&str, &[&str], &str)] = &[
        (m::MUST_DEFINE_ONE, &["<REPORT_CATALOG_RELATIVE_PATH>"], "<REPORT_CATALOG_RELATIVE_PATH> must define one or more [[report]] entries"),
        (m::REPORT_USES_UNSUPPORTED, &["<report>", "<report2>"], "report '<report>' uses unsupported kind '<report2>'"),
        (m::REPORT_FIELD_MUST, &["<report>", "<field>"], "report '<report>' field '<field>' must be a normalized relative path"),
        (m::DUPLICATE_REPORT_ID, &["<report>", "<REPORT_CATALOG_RELATIVE_PATH>"], "duplicate report id '<report>' in <REPORT_CATALOG_RELATIVE_PATH>"),
        (m::REPORT_ID_DOES, &["<metadata>", "<report>"], "report id '<metadata>' does not match catalog id '<report>'"),
        (m::STATE_AS, &["<escape_label>", "<sanitize_node_id>"], "  state \"<escape_label>\" as <sanitize_node_id>"),
        (m::FAILED_TO_CREATE, &["<path>"], "failed to create <path>"),
        (m::FAILED_TO_RENDER, &["<absolute_spec_path>"], "failed to render Mermaid from <absolute_spec_path>"),
        (m::FAILED_TO_PARSE, &["<absolute_spec_path>"], "failed to parse semantic spec <absolute_spec_path>"),
        (m::REPORTING_TEMPLATES_MUST, &["<family>"], "reporting.templates.<family> must not define both 'source' and 'path'"),
        (m::REPORTING_TEMPLATES_MUST_2, &["<family>"], "reporting.templates.<family> must define either 'source' or 'path'"),
        (m::REPO_TEMPLATE, &["<to_forward_slash>"], "repo-template/<to_forward_slash>"),
        (m::ENTRYPOINT_MUST_REMAIN, &["<report_root>"], "entrypoint must remain under <report_root>"),
        (m::ARTIFACT_MUST_REMAIN_2, &["<latest_report_root>"], "artifact must remain under <latest_report_root>"),
        (m::REPORT_WRITE_FAILED, &["<path>"], "failed to write <path>"),
        (m::REPORT_CATALOG_PARSE, &["<path>"], "failed to parse report catalog <path>"),
        (m::REPORT_CATALOG_OUTPUT, &[], "invalid report catalog output"),
        (m::REPORT_TIME_FORMAT, &[], "failed to format report timestamp"),
        (m::REPORT_OUTPUT_PATH, &["<path>", "<message>"], "invalid report output path <path>: <message>"),
        (m::REPORT_COPY_ARTIFACT, &["<from>", "<to>"], "failed to copy report artifact <from> to <to>"),
        (m::REPORT_SERIALIZE_METADATA, &[], "failed to serialize report metadata"),
        (m::RENDER_MANY_SERIALIZE, &[], "failed to serialize render-many manifest"),
        (m::RENDER_MANY_SOURCE, &["<source_path>"], "failed to render source entry <source_path>"),
        (m::RENDER_MANY_ENTRY, &[], "failed to load render-many source entry"),
        (m::RENDER_MANY_TEMPLATE, &[], "failed to resolve render-many template"),
        (m::INDEX_PARSE_METADATA, &["<path>"], "failed to parse report metadata <path>"),
        (m::INDEX_OUTPUT, &["<path>"], "invalid report output <path>"),
        (m::INDEX_INVALID_METADATA, &["<path>", "<message>"], "invalid report metadata <path>: <message>"),
        (m::SOURCE_ENTRY_METADATA, &["<path>"], "invalid metadata in <path>"),
        (m::MANIFEST_TIME_FORMAT, &[], "failed to format publish-manifest timestamp"),
        (m::MANIFEST_ARTIFACT, &["<report_id>", "<path>"], "invalid publish-manifest artifact path for <report_id> <path>"),
        (m::MANIFEST_SERIALIZE, &[], "failed to serialize publish manifest"),
        (m::SPEC_PARSE_TOML, &[], "failed to parse semantic spec TOML"),
        (m::SPEC_UNSUPPORTED_KIND, &["<kind>"], "unsupported semantic spec kind '<kind>'"),
        (m::SPEC_SERIALIZE_JSON, &[], "failed to serialize semantic spec JSON"),
    ];

    #[test]
    fn templates_render_their_former_format_output() {
        for (template, args, expected) in ROWS {
            let args: Vec<&dyn Display> = args.iter().map(|arg| arg as &dyn Display).collect();
            let rendered = sc_error::fill(template, &args);
            assert_eq!(rendered, *expected);
            assert!(!rendered.contains('{'), "{rendered}");
        }
    }
}
