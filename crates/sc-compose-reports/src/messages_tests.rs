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
        (m::SMOKE_FIXTURE_MUST, &["<fixture_path>", "<workspace_root>"], "smoke fixture <fixture_path> must remain under workspace root <workspace_root>"),
        (m::FAILED_TO_CANONICALIZE, &["<workspace_root>"], "failed to canonicalize workspace root <workspace_root>"),
        (m::STATE_AS, &["<escape_label>", "<sanitize_node_id>"], "  state \"<escape_label>\" as <sanitize_node_id>"),
        (m::FAILED_TO_RESOLVE, &["<joined>"], "failed to resolve <joined>"),
        (m::FAILED_TO_CREATE, &["<path>"], "failed to create <path>"),
        (m::FAILED_TO_RENDER, &["<absolute_spec_path>"], "failed to render Mermaid from <absolute_spec_path>"),
        (m::FAILED_TO_READ, &["<absolute_spec_path>"], "failed to read semantic spec <absolute_spec_path>"),
        (m::FAILED_TO_PARSE, &["<absolute_spec_path>"], "failed to parse semantic spec <absolute_spec_path>"),
        (m::REPORTING_TEMPLATES_MUST, &["<family>"], "reporting.templates.<family> must not define both 'source' and 'path'"),
        (m::REPORTING_TEMPLATES_MUST_2, &["<family>"], "reporting.templates.<family> must define either 'source' or 'path'"),
        (m::REPO_TEMPLATE, &["<to_forward_slash>"], "repo-template/<to_forward_slash>"),
        (m::TEMPLATE_MUST_END, &["<file_name>"], "template '<file_name>' must end with .j2"),
        (m::ENTRYPOINT_MUST_REMAIN, &["<report_root>"], "entrypoint must remain under <report_root>"),
        (m::ARTIFACT_MUST_REMAIN_2, &["<latest_report_root>"], "artifact must remain under <latest_report_root>"),
        (m::REPORT_WRITE_FAILED, &["<path>"], "failed to write <path>"),
        (m::REPORT_CATALOG_READ, &["<path>"], "failed to read report catalog <path>"),
        (m::REPORT_CATALOG_PARSE, &["<path>"], "failed to parse report catalog <path>"),
        (m::REPORT_CATALOG_OUTPUT, &[], "invalid report catalog output"),
        (m::REPORT_TEMPLATE_FAMILY, &["<family>", "<supported>"], "unknown shared template family '<family>'; supported families: <supported>"),
        (m::REPORT_TEMPLATE_READ, &["<path>"], "failed to read report template <path>"),
        (m::REPORT_TEMPLATE_PATH, &["<path>", "<message>"], "invalid report template path <path>: <message>"),
        (m::REPORT_TIME_FORMAT, &[], "failed to format report timestamp"),
        (m::REPORT_OUTPUT_PATH, &["<path>", "<message>"], "invalid report output path <path>: <message>"),
        (m::REPORT_COPY_ARTIFACT, &["<from>", "<to>"], "failed to copy report artifact <from> to <to>"),
        (m::REPORT_SERIALIZE_METADATA, &[], "failed to serialize report metadata"),
        (m::RENDER_MANY_GLOB, &["<glob>"], "invalid source glob '<glob>'"),
        (m::RENDER_MANY_WALK, &["<glob>"], "failed to walk source glob '<glob>'"),
        (m::RENDER_MANY_PATH, &["<path>"], "invalid render-many path <path>"),
        (m::RENDER_MANY_ROOT, &["<path>"], "failed to canonicalize render-many workspace root <path>"),
        (m::RENDER_MANY_DUPLICATE, &["<path>"], "multiple sources produce report output <path>"),
        (m::RENDER_MANY_SERIALIZE, &[], "failed to serialize render-many manifest"),
        (m::RENDER_MANY_SOURCE, &["<source_path>"], "failed to render source entry <source_path>"),
        (m::RENDER_MANY_ENTRY, &[], "failed to load render-many source entry"),
        (m::RENDER_MANY_TEMPLATE, &[], "failed to resolve render-many template"),
        (m::INDEX_READ_METADATA, &["<path>"], "failed to read report metadata <path>"),
        (m::INDEX_PARSE_METADATA, &["<path>"], "failed to parse report metadata <path>"),
        (m::INDEX_OUTPUT, &["<path>"], "invalid report output <path>"),
        (m::INDEX_INVALID_METADATA, &["<path>", "<message>"], "invalid report metadata <path>: <message>"),
        (m::INDEX_INSPECT, &["<path>"], "failed to inspect report evidence <path>"),
        (m::INDEX_MISSING_EVIDENCE, &["<report_id>", "<paths>"], "missing required report evidence for <report_id>: <paths>"),
        (m::SOURCE_ENTRY_READ, &["<path>"], "failed to read source entry <path>"),
        (m::SOURCE_ENTRY_METADATA, &["<path>"], "invalid metadata in <path>"),
        (m::MANIFEST_TIME_FORMAT, &[], "failed to format publish-manifest timestamp"),
        (m::MANIFEST_ARTIFACT, &["<report_id>", "<path>"], "invalid publish-manifest artifact path for <report_id> <path>"),
        (m::MANIFEST_ARCHIVE_ROOT, &["<path>"], "failed to inspect archive root <path>"),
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
