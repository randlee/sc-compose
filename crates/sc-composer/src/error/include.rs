use sc_error::{Class, Code};

use crate::diagnostics::{DiagnosticCode, ErrorClass};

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
