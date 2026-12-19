//! Every `Error` method.

use sc_error::{Class, Code, Error, Severity};
use std::error::Error as StdError;
use std::fmt;

mod codes {
    sc_error::error_codes! {
    classes { RESOLVE, NOTICE }
    T_MISSING as t_missing(path) => RESOLVE, Error, "cannot find {path}", "check {path}";
    T_FAMILY as t_family() => RESOLVE, Error, "family code", "";
    T_NOTE as t_note(what) => NOTICE, Warning, "note {what}", "";
    }
}

#[derive(Debug)]
struct Cause(&'static str);
impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
impl StdError for Cause {}

#[derive(Debug, PartialEq)]
struct Located {
    line: u32,
}

const fn assert_send_sync<T: Send + Sync + 'static>() {}
const _: () = assert_send_sync::<Error>();
const _: () = assert_send_sync::<Class>();
const _: () = assert_send_sync::<Code>();

#[test]
fn new_binds_args_in_param_order() {
    let err = Error::new(codes::T_MISSING, &[&"a.txt"]);
    assert_eq!(err.message(), "cannot find a.txt");
    assert_eq!(err.hint(), "check a.txt");
    assert_eq!(err.code(), Some(codes::T_MISSING));
    assert_eq!(err.class(), codes::RESOLVE);
    assert_eq!(err.severity(), Severity::Error);
}

#[test]
fn new_with_wrong_arg_count_never_panics() {
    assert_eq!(
        Error::new(codes::T_MISSING, &[]).message(),
        "cannot find <missing:path>"
    );
    assert_eq!(
        Error::new(codes::T_MISSING, &[&1, &2, &3]).message(),
        "cannot find 1"
    );
    assert_eq!(Error::new(codes::T_FAMILY, &[&1]).message(), "family code");
}

#[test]
fn uncoded_has_no_code_and_keeps_its_class() {
    let err = Error::uncoded(codes::RESOLVE, "free {text}");
    assert_eq!(err.code(), None);
    assert_eq!(err.class(), codes::RESOLVE);
    assert_eq!(err.message(), "free {text}");
    assert_eq!(err.hint(), "");
    assert_eq!(err.severity(), Severity::Error);
    assert_eq!(err.to_string(), "free {text}");
}

#[test]
fn with_class_overrides_the_row_class_only() {
    let err = codes::t_family().with_class(codes::NOTICE);
    assert_eq!(err.class(), codes::NOTICE);
    assert_eq!(err.code().map(Code::class), Some(codes::RESOLVE));
    assert_eq!(err.fields().class, codes::NOTICE);
    assert_eq!(err.message(), "family code");
}

#[test]
fn with_message_replaces_message_and_keeps_code_and_hint() {
    let err = codes::t_missing("a").with_message("rewritten");
    assert_eq!(err.message(), "rewritten");
    assert_eq!(err.to_string(), "rewritten");
    assert_eq!(err.code(), Some(codes::T_MISSING));
    assert_eq!(err.hint(), "check a");
}

#[test]
fn with_message_on_uncoded_replaces_the_message() {
    let err = Error::uncoded(codes::RESOLVE, "one").with_message("two");
    assert_eq!(err.message(), "two");
    assert_eq!(err.code(), None);
}

#[test]
fn detail_round_trips_by_type_and_the_same_type_replaces() {
    let err = codes::t_family().with_detail(Located { line: 4 });
    assert_eq!(err.detail::<Located>(), Some(&Located { line: 4 }));
    assert_eq!(err.detail::<String>(), None);
    let err = err.with_detail(Located { line: 5 });
    assert_eq!(err.detail::<Located>(), Some(&Located { line: 5 }));
    assert_eq!(codes::t_family().detail::<Located>(), None);
}

#[test]
fn source_is_reachable_through_std_error() {
    let err = codes::t_family().with_source(Cause("root"));
    let source = StdError::source(&err).expect("source");
    assert_eq!(source.to_string(), "root");
    assert!(source.downcast_ref::<Cause>().is_some());
    assert!(StdError::source(&codes::t_family()).is_none());
}

#[test]
fn source_accepts_boxed_and_nested_errors() {
    let boxed: Box<dyn StdError + Send + Sync> = Box::new(Cause("boxed"));
    assert_eq!(
        codes::t_family().with_source(boxed).fields().sources.len(),
        1
    );
    let inner = codes::t_missing("in").with_source(Cause("deep"));
    let outer = codes::t_family().with_source(inner);
    let fields = outer.fields();
    let chain: Vec<String> = fields.sources.iter().map(ToString::to_string).collect();
    assert_eq!(chain, ["cannot find in", "deep"]);
}

#[test]
fn fields_reports_everything() {
    let err = codes::t_note("x").with_source(Cause("why"));
    let fields = err.fields();
    assert_eq!(fields.code, Some(codes::T_NOTE));
    assert_eq!(fields.class, codes::NOTICE);
    assert_eq!(fields.severity, Severity::Warning);
    assert_eq!(fields.message, "note x");
    assert_eq!(fields.hint, "");
    assert_eq!(fields.sources.len(), 1);
    let bare = Error::uncoded(codes::NOTICE, "m").fields().code;
    assert_eq!(bare, None);
}

#[test]
fn display_is_the_message_and_debug_names_code_without_the_detail() {
    let err = codes::t_missing("p").with_detail(Located { line: 99 });
    assert_eq!(err.to_string(), "cannot find p");
    let debug = format!("{err:?}");
    assert!(debug.contains("T_MISSING"), "{debug}");
    assert!(debug.contains("cannot find p"), "{debug}");
    assert!(debug.contains("details: 1"), "{debug}");
    assert!(!debug.contains("99"), "{debug}");
}

#[test]
fn clone_shares_source_and_detail() {
    let err = codes::t_missing("p")
        .with_source(Cause("c"))
        .with_detail(Located { line: 1 })
        .with_class(codes::NOTICE);
    let copy = err.clone();
    assert_eq!(copy.message(), err.message());
    assert_eq!(copy.class(), codes::NOTICE);
    assert_eq!(copy.code(), err.code());
    assert_eq!(copy.detail::<Located>(), Some(&Located { line: 1 }));
    assert_eq!(copy.fields().sources.len(), 1);
}

#[test]
fn error_crosses_threads_and_boxes() {
    let err = codes::t_missing("t").with_source(Cause("c"));
    let text = std::thread::spawn(move || err.to_string())
        .join()
        .expect("join");
    assert_eq!(text, "cannot find t");
    let boxed: Box<dyn StdError + Send + Sync> = Box::new(codes::t_family());
    assert_eq!(boxed.to_string(), "family code");
}

#[test]
fn details_of_different_types_coexist_and_survive_clone() {
    let err = codes::t_family()
        .with_detail(Located { line: 1 })
        .with_detail(String::from("chain"))
        .with_detail(7_u32)
        .with_detail(Located { line: 2 });
    assert_eq!(err.detail::<Located>(), Some(&Located { line: 2 }));
    assert_eq!(err.detail::<String>().map(String::as_str), Some("chain"));
    assert_eq!(err.detail::<u32>(), Some(&7));
    assert_eq!(err.detail::<u64>(), None);
    assert!(format!("{err:?}").contains("details: 3"));
    assert_eq!(err.clone().detail::<u32>(), Some(&7));
}

#[test]
fn message_is_borrowed_and_fixed_at_construction() {
    let err = codes::t_missing("a");
    let first: &str = err.message();
    assert_eq!(first, "cannot find a");
    assert!(
        core::ptr::eq(first, err.message()),
        "same buffer on every call"
    );
    assert_eq!(err.fields().message, "cannot find a");
}

#[test]
fn with_severity_overrides_the_row_default_for_that_error_only() {
    let err = codes::t_family().with_severity(Severity::Warning);
    assert_eq!(err.severity(), Severity::Warning);
    assert_eq!(err.fields().severity, Severity::Warning);
    assert_eq!(err.code().map(Code::severity), Some(Severity::Error));
    assert_eq!(codes::t_family().severity(), Severity::Error);
    let note = codes::t_note("n").with_severity(Severity::Error);
    assert_eq!(note.severity(), Severity::Error);
    let bare = Error::uncoded(codes::NOTICE, "m").with_severity(Severity::Info);
    assert_eq!(bare.severity(), Severity::Info);
}
