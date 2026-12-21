//! Every message template renders the text its former `format!` produced.

#[cfg(test)]
mod tests {
    use crate::messages as m;

    /// `(template, sample arguments, text the former format! produced)`.
    #[rustfmt::skip]
    const ROWS: &[(&str, &[&str], &str)] = &[
        (m::SAMPLE_VARS_JSON, &["<meta>"], "<meta>.sample-vars.json"),
        (m::EXAMPLE_PACK_NAME, &["<name>", "<paths>"], "example pack name `<name>` is ambiguous between <paths>"),
        (m::FAILED_TO_PARSE, &["<manifest_path>"], "failed to parse <manifest_path>"),
        (m::INVALID_TEMPLATE_JSON, &["<key>", "<error>"], "invalid template.json input_defaults key `<key>`: <error>"),
        (m::PACK_NOT_RENDERABLE, &["<name>", "2"], "template pack <name> is not renderable because it has 2 root-level `*.j2` files"),
        (m::PACK_ROLLBACK_FAILED, &["<path>", "<cleanup>"], "failed to remove partial import <path>: <cleanup>"),
    ];

    #[test]
    fn templates_render_their_former_format_output() {
        for (template, args, expected) in ROWS {
            let args: Vec<&dyn std::fmt::Display> = args
                .iter()
                .map(|arg| arg as &dyn std::fmt::Display)
                .collect();
            let rendered = sc_error::fill(template, &args);
            assert_eq!(rendered, *expected);
            assert!(
                !rendered.contains('{'),
                "unfilled placeholder in {rendered}"
            );
        }
    }
}
