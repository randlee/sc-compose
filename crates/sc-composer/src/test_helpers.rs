#![cfg(test)]

//! Shared helpers for validation tests.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::diagnostics::Diagnostic;
use crate::fs_fixture::{temp_root, write_file};
use crate::types::{
    ComposeMode, ComposePolicy, ComposeRequest, ConfiningRoot, InputValue, VariableName,
};
use crate::{ValidationReport, validate};

pub(crate) fn file_request(root: &Path, template: impl Into<PathBuf>) -> ComposeRequest {
    file_request_with_policy(root, template, ComposePolicy::default())
}

pub(crate) fn file_request_with_policy(
    root: &Path,
    template: impl Into<PathBuf>,
    policy: ComposePolicy,
) -> ComposeRequest {
    ComposeRequest {
        runtime: None,
        mode: ComposeMode::File {
            template_path: template.into(),
        },
        root: ConfiningRoot::new(root).expect("test root is valid"),
        vars_input: BTreeMap::new(),
        vars_env: BTreeMap::new(),
        vars_defaults: BTreeMap::new(),
        guidance_block: None,
        user_prompt: None,
        policy,
    }
}

pub(crate) fn validate_template(
    source: &str,
    policy: ComposePolicy,
    vars: BTreeMap<String, InputValue>,
) -> ValidationReport {
    let root = temp_root("validate-template");
    let template = "template.md.j2";
    write_file(&root.join(template), source);
    let mut request = file_request_with_policy(&root, template, policy);
    request.vars_input = vars
        .into_iter()
        .map(|(name, value)| {
            (
                VariableName::new(name).expect("test variable name is valid"),
                value,
            )
        })
        .collect();
    validate(&request).expect("validate test template")
}

pub(crate) fn assert_has_code(diagnostics: &[Diagnostic], code: sc_error::Code) {
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic.code == code),
        "expected diagnostic code {code:?} in {diagnostics:#?}"
    );
}

pub(crate) fn assert_lacks_code(diagnostics: &[Diagnostic], code: sc_error::Code) {
    assert!(
        diagnostics.iter().all(|diagnostic| diagnostic.code != code),
        "unexpected diagnostic code {code:?} in {diagnostics:#?}"
    );
}

pub(crate) fn attempted_paths(error: &crate::ComposeError) -> &[PathBuf] {
    error
        .detail::<crate::AttemptedPaths>()
        .map_or(&[], |paths| paths.0.as_slice())
}
