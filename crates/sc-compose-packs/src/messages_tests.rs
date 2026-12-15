//! Every message template renders the text its former `format!` produced.

#[cfg(test)]
mod tests {
    use std::fmt::Display;

    use crate::messages as m;

    /// `(template, sample arguments, text the former format! produced)`.
    #[rustfmt::skip]
    const ROWS: &[(&str, &[&str], &str)] = &[
        (m::FAILED_TO_READ, &["<meta>"], "failed to read example <meta>"),
        (m::SAMPLE_VARS_JSON, &["<meta>"], "<meta>.sample-vars.json"),
        (m::FAILED_TO_CREATE, &["<source_dir>"], "failed to create user template root <source_dir>"),
        (m::FAILED_TO_WRITE, &["<readme>"], "failed to write <readme>"),
        (m::FAILED_TO_INSPECT, &["<source>"], "failed to inspect <source>"),
        (m::FAILED_TO_RESOLVE, &["<source>"], "failed to resolve template source <source>"),
        (m::FAILED_TO_RESOLVE_2, &["<source_dir>"], "failed to resolve <source_dir>"),
        (m::FAILED_TO_INSPECT_2, &["<path>"], "failed to inspect <path>"),
        (m::FAILED_TO_READ_2, &["<path>"], "failed to read <path>"),
        (m::FAILED_TO_ENUMERATE, &["<path>"], "failed to enumerate <path>"),
        (m::EXAMPLE_PACK_NAME, &["<name>", "<paths>"], "example pack name `<name>` is ambiguous between <paths>"),
        (m::FAILED_TO_READ_3, &["<manifest_path>"], "failed to read <manifest_path>"),
        (m::FAILED_TO_PARSE, &["<manifest_path>"], "failed to parse <manifest_path>"),
        (m::INVALID_TEMPLATE_JSON, &["<key>", "<error>"], "invalid template.json input_defaults key `<key>`: <error>"),
        (m::FAILED_TO_CREATE_2, &["<destination>"], "failed to create <destination>"),
        (m::FAILED_TO_INSPECT_3, &["<source_path>"], "failed to inspect <source_path>"),
        (m::FAILED_TO_CREATE_3, &["<destination_path>"], "failed to create <destination_path>"),
        (m::FAILED_TO_INSPECT_4, &["<source>"], "failed to inspect <source>"),
        (m::FAILED_TO_COPY, &["<source>", "<context>"], "failed to copy <source> into <context>"),
    ];

    #[test]
    fn templates_render_their_former_format_output() {
        for (template, args, expected) in ROWS {
            let args: Vec<&dyn Display> = args.iter().map(|arg| arg as &dyn Display).collect();
            assert_eq!(sc_composer::fill(template, &args), *expected);
        }
    }
}
