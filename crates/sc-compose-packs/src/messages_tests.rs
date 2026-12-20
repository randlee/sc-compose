//! Every message template renders the text its former `format!` produced.

#[cfg(test)]
mod tests {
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
        (m::FAILED_TO_READ_2, &["<path>"], "failed to read <path>"),
        (m::FAILED_TO_ENUMERATE, &["<path>"], "failed to enumerate <path>"),
        (m::EXAMPLE_PACK_NAME, &["<name>", "<paths>"], "example pack name `<name>` is ambiguous between <paths>"),
        (m::FAILED_TO_PARSE, &["<manifest_path>"], "failed to parse <manifest_path>"),
        (m::INVALID_TEMPLATE_JSON, &["<key>", "<error>"], "invalid template.json input_defaults key `<key>`: <error>"),
        (m::FAILED_TO_CREATE_2, &["<destination>"], "failed to create <destination>"),
        (m::FAILED_TO_COPY, &["<source>", "<context>"], "failed to copy <source> into <context>"),
        (m::PACK_DIR_SYMLINK, &["<path>"], "directory symlink is not supported: <path>"),
        (m::PACK_NO_NAME, &[], "source has no usable name; pass an explicit name"),
        (m::PACK_DEST_INSIDE, &[], "destination must be outside the source directory"),
        (m::PACK_INVALID_NAME, &["\"../x\""], "invalid template pack name \"../x\"; use a single name without path separators or a drive prefix"),
        (m::PACK_NOT_RENDERABLE, &["<name>", "2"], "template pack <name> is not renderable because it has 2 root-level `*.j2` files"),
        (m::PACK_ROLLBACK_FAILED, &["<path>", "<cleanup>"], "failed to remove partial import <path>: <cleanup>"),
        (m::PACK_SYMLINK, &["<path>"], "symlink is not supported: <path>"),
        (m::PACK_NOT_REGULAR, &["<path>"], "not a regular file: <path>"),
        (m::PACK_STORE_REQUIRED, &["<operation>", "<noun>"], "TemplateStore::<operation> requires <noun> store"),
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
