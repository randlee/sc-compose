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
        (m::FAILED_TO_CANONICALIZE_2, &["<root>"], "failed to canonicalize workspace root <root>"),
        (m::FAILED_TO_RESOLVE, &["<joined>"], "failed to resolve <joined>"),
        (m::FAILED_TO_CREATE, &["<path>"], "failed to create <path>"),
        (m::FAILED_TO_RENDER, &["<absolute_spec_path>"], "failed to render Mermaid from <absolute_spec_path>"),
        (m::FAILED_TO_READ, &["<absolute_spec_path>"], "failed to read semantic spec <absolute_spec_path>"),
        (m::FAILED_TO_PARSE, &["<absolute_spec_path>"], "failed to parse semantic spec <absolute_spec_path>"),
        (m::REPORTING_TEMPLATES_MUST, &["<family>"], "reporting.templates.<family> must not define both 'source' and 'path'"),
        (m::REPORTING_TEMPLATES_MUST_2, &["<family>"], "reporting.templates.<family> must define either 'source' or 'path'"),
        (m::REPO_TEMPLATE, &["<to_forward_slash>"], "repo-template/<to_forward_slash>"),
        (m::TEMPLATE_MUST_END, &["<file_name>"], "template '<file_name>' must end with .j2"),
        (m::ARTIFACT_MUST_REMAIN, &["<latest_report_root>", "<message>"], "artifact must remain under <latest_report_root>: <message>"),
        (m::ENTRYPOINT_MUST_REMAIN, &["<report_root>"], "entrypoint must remain under <report_root>"),
        (m::ARTIFACT_MUST_REMAIN_2, &["<latest_report_root>"], "artifact must remain under <latest_report_root>"),
    ];

    #[test]
    fn templates_render_their_former_format_output() {
        for (template, args, expected) in ROWS {
            let args: Vec<&dyn Display> = args.iter().map(|arg| arg as &dyn Display).collect();
            assert_eq!(sc_composer::fill(template, &args), *expected);
        }
    }
}
