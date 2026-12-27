//! CDATA advice follows the rendering root while naming the included source.
use sc_composer::{ComposePolicy, ComposeRequest, ConfiningRoot, DiagnosticSeverity, lint_request};

#[test]
fn included_extensionless_cdata_uses_root_escaping_and_leaf_location() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    let fragment = root.join("fragment");
    std::fs::write(&fragment, "prefix\n<a><![CDATA[{{ value }}]]></a>\n").unwrap();
    for (name, count) in [("main.xml.j2", 1), ("main.md.j2", 0)] {
        let path = root.join(name);
        std::fs::write(&path, "@<fragment>\n").unwrap();
        let request = ComposeRequest::file(
            path.clone(),
            ConfiningRoot::new(&root).unwrap(),
            ComposePolicy::default(),
        );
        let diagnostics = lint_request(&request).unwrap();
        assert_eq!(diagnostics.len(), count, "{diagnostics:?}");
        if let Some(diagnostic) = diagnostics.first() {
            assert_eq!(diagnostic.code.wire(), "WARN_LINT_CDATA_UNNEEDED");
            assert_eq!(diagnostic.severity, DiagnosticSeverity::Warning);
            assert_eq!(diagnostic.path.as_ref(), Some(&fragment));
            assert_eq!(diagnostic.line, Some(2));
            assert_eq!(diagnostic.column, Some(13));
            assert_eq!(diagnostic.include_chain, vec![path, fragment.clone()]);
        }
    }
}
