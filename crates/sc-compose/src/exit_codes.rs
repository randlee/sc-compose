pub const SUCCESS: i32 = 0;
pub const DRIFT: i32 = 1;
pub const VALIDATION_OR_RENDER_FAIL: i32 = 2;
pub const USAGE_FAIL: i32 = 3;

/// Exit status for a failure of the given class.
pub const fn for_class(class: sc_composer::ErrorClass) -> i32 {
    use sc_composer::ErrorClass::{Config, Extract, Include, Notice, Render, Resolve, Validation};
    match class {
        Resolve | Config => USAGE_FAIL,
        Include | Validation | Render | Extract => VALIDATION_OR_RENDER_FAIL,
        Notice => SUCCESS,
    }
}

#[cfg(test)]
mod tests {
    use sc_composer::{DiagnosticCode, ErrorClass, ErrorClass::*};

    const V190: &[(&str, ErrorClass, i32, Option<&str>)] =
        include!("../../sc-composer/tests/data/error_class_v190.in");

    #[test]
    fn every_code_keeps_its_v190_exit_status() {
        assert_eq!(V190.len(), DiagnosticCode::ALL.len());
        for (code, (wire, _, exit, _)) in DiagnosticCode::ALL.iter().zip(V190) {
            assert_eq!(code.as_str(), *wire);
            assert_eq!(super::for_class(code.class()), *exit, "{wire}");
        }
    }
}
