use crate::fs_fixture::{temp_root, write_bytes, write_file};
use crate::include::expand_includes;
use crate::{ComposeError, ComposePolicy, ConfiningRoot, DiagnosticCode};

#[test]
fn binary_include_target_is_config_read_error() {
    let root = temp_root("d12-binary-include");
    write_file(&root.join("root.md.j2"), "@<binary.inc>\n");
    write_bytes(&root.join("binary.inc"), &[b'v', 0xff, b'x']);

    let error = expand_includes(
        root.join("root.md.j2"),
        &ConfiningRoot::new(&root).expect("confining root"),
        &ComposePolicy::default(),
    )
    .expect_err("binary target must not be rendered as text");

    assert!(
        matches!(error, ComposeError::Include(include) if include.code() == DiagnosticCode::ErrConfigRead)
    );
}
