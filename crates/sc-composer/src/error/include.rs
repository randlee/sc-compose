use std::path::PathBuf;

use sc_error::{Class, Code, Error};

use crate::diagnostics::{DiagnosticCode, ErrorClass};

/// Include chain recorded as the typed detail of an include failure.
#[derive(Clone, Debug)]
pub(crate) struct IncludeChain(pub(crate) Vec<PathBuf>);

/// Attach the include chain as the error's typed detail.
pub(crate) fn include_error(error: Error, chain: &[PathBuf]) -> Error {
    error.with_detail(IncludeChain(chain.to_vec()))
}

/// Return the include chain captured for the failure.
#[must_use]
pub fn include_chain(error: &Error) -> &[PathBuf] {
    error.detail::<IncludeChain>().map_or(&[], |chain| &chain.0)
}

// Bridge to the enums the other families still use; removed with them.
pub(crate) fn diagnostic_code(code: Code) -> DiagnosticCode {
    *DiagnosticCode::ALL
        .iter()
        .find(|candidate| candidate.as_str() == code.wire())
        .expect("every declared code has a DiagnosticCode")
}

pub(crate) fn error_class(class: Class) -> ErrorClass {
    match class.name() {
        "RESOLVE" => ErrorClass::Resolve,
        "INCLUDE" => ErrorClass::Include,
        "VALIDATION" => ErrorClass::Validation,
        "RENDER" => ErrorClass::Render,
        "CONFIG" => ErrorClass::Config,
        "EXTRACT" => ErrorClass::Extract,
        _ => ErrorClass::Notice,
    }
}
