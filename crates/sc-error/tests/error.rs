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

impl sc_error::Detail for Located {
    fn field(&self) -> (&'static str, sc_error::Field) {
        ("location", i64::from(self.line).into())
    }
}
#[derive(Debug, PartialEq)]
struct Chain(String);
impl sc_error::Detail for Chain {
    fn field(&self) -> (&'static str, sc_error::Field) {
        ("chain", self.0.clone().into())
    }
}
#[derive(Debug, PartialEq)]
struct Count(u32);
impl sc_error::Detail for Count {
    fn field(&self) -> (&'static str, sc_error::Field) {
        ("count", i64::from(self.0).into())
    }
}

const fn assert_send_sync<T: Send + Sync + 'static>() {}
const _: () = assert_send_sync::<Error>();
const _: () = assert_send_sync::<Class>();
const _: () = assert_send_sync::<Code>();

#[test]
fn new_binds_args_in_param_order() {
    let err = Error::new(codes::T_MISSING, &[&"a.txt"]);
    assert_eq!(err.message(), "cannot find a.txt");
    assert_eq!(err.fields().hints.pop().unwrap_or_default(), "check a.txt");
    assert_eq!(err.code(), codes::T_MISSING);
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
fn internal_code_can_keep_an_explicit_class_and_custom_message() {
    let err = sc_error::Error::internal("free {text}")
        .with_class(codes::RESOLVE)
        .with_message("free {text}");
    assert_eq!(err.code(), sc_error::standard::ERR_INTERNAL);
    assert_eq!(err.class(), codes::RESOLVE);
    assert_eq!(err.message(), "free {text}");
    assert!(!err.fields().hints.pop().unwrap_or_default().is_empty());
    assert_eq!(err.severity(), Severity::Error);
    assert_eq!(err.to_string(), "free {text}");
}

#[test]
fn with_class_overrides_the_row_class_only() {
    let err = codes::t_family().with_class(codes::NOTICE);
    assert_eq!(err.class(), codes::NOTICE);
    assert_eq!(err.code().class(), codes::RESOLVE);
    assert_eq!(err.fields().class, codes::NOTICE);
    assert_eq!(err.message(), "family code");
}

#[test]
fn with_message_replaces_message_and_keeps_code_and_hint() {
    let err = codes::t_missing("a").with_message("rewritten");
    assert_eq!(err.message(), "rewritten");
    assert_eq!(err.to_string(), "rewritten");
    assert_eq!(err.code(), codes::T_MISSING);
    assert_eq!(err.fields().hints.pop().unwrap_or_default(), "check a");
}

#[test]
fn with_message_on_internal_replaces_the_message() {
    let err = sc_error::Error::internal("one")
        .with_class(codes::RESOLVE)
        .with_message("one")
        .with_message("two");
    assert_eq!(err.message(), "two");
    assert_eq!(err.code(), sc_error::standard::ERR_INTERNAL);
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
    assert_eq!(codes::t_family().with_source(boxed).fields().cause.len(), 1);
    let inner = codes::t_missing("in").with_source(Cause("deep"));
    let outer = codes::t_family().with_source(inner);
    let fields = outer.fields();
    assert_eq!(fields.cause.len(), 1);
    let sc_error::Cause::Error {
        message, document, ..
    } = &fields.cause[0]
    else {
        panic!("nested document")
    };
    assert_eq!(message, "cannot find in");
    assert!(document.ends_with("\"cause\":[{\"message\":\"deep\"}]}"));
}

#[test]
fn fields_reports_everything() {
    let err = codes::t_note("x").with_source(Cause("why"));
    let fields = err.fields();
    assert_eq!(fields.code, codes::T_NOTE);
    assert_eq!(fields.class, codes::NOTICE);
    assert_eq!(fields.severity, Severity::Warning);
    assert_eq!(fields.message, "note x");
    assert_eq!(fields.hints, [""]);
    assert_eq!(fields.cause.len(), 1);
    let bare = sc_error::Error::internal("m")
        .with_class(codes::NOTICE)
        .with_message("m")
        .fields()
        .code;
    assert_eq!(bare, sc_error::standard::ERR_INTERNAL);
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
        .with_source(Cause("why not"))
        .with_detail(Located { line: 1 })
        .with_class(codes::NOTICE);
    let copy = err.clone();
    assert_eq!(copy.message(), err.message());
    assert_eq!(copy.class(), codes::NOTICE);
    assert_eq!(copy.code(), err.code());
    assert_eq!(copy.detail::<Located>(), Some(&Located { line: 1 }));
    assert_eq!(copy.fields().cause.len(), 1);
}

#[test]
fn error_crosses_threads_and_boxes() {
    let err = codes::t_missing("t").with_source(Cause("why not"));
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
        .with_detail(Chain(String::from("chain")))
        .with_detail(Count(7))
        .with_detail(Located { line: 2 });
    assert_eq!(err.detail::<Located>(), Some(&Located { line: 2 }));
    assert_eq!(
        err.detail::<Chain>().map(|value| value.0.as_str()),
        Some("chain")
    );
    assert_eq!(err.detail::<Count>(), Some(&Count(7)));
    assert_eq!(err.detail::<u64>(), None);
    assert!(format!("{err:?}").contains("details: 3"));
    assert_eq!(err.clone().detail::<Count>(), Some(&Count(7)));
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
#[cfg(debug_assertions)]
#[should_panic(expected = "contains its source text")]
fn with_message_after_with_source_applies_the_same_rule() {
    let _ = codes::t_missing("p")
        .with_source(Cause("whole cause"))
        .with_message("failed: whole cause");
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "contains its source text")]
fn with_source_after_with_message_applies_the_same_rule() {
    let _ = codes::t_missing("p")
        .with_message("failed: whole cause")
        .with_source(Cause("whole cause"));
}
