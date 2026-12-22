//! Named templates preserve the previous formatted text.
#![cfg(test)]
use super::messages as m;

#[test]
fn templates_render_their_former_format_output() {
    let rows: &[(&str, &[&str], &str)] = &[
        (
            m::RECONCILE_IDS,
            &["a b"],
            "reconcile with bd show a b before pouring again",
        ),
        (
            m::OUTPUT_PARENT_MISSING,
            &["p", "q"],
            "parent directory `p` for `q` must exist",
        ),
        (
            m::OUTPUT_PARENT_NOT_DIRECTORY,
            &["p"],
            "parent `p` must be a directory",
        ),
        (
            m::APPLY_PARTIAL_WRITES,
            &["c", "1", "3", "2"],
            "c; applied 1 of 3 writes, 2 pending; rerun the same command to finish",
        ),
        (
            m::READBACK_FAILED,
            &["c"],
            "read-back failed after writes: c",
        ),
        (
            m::INSPECT_DESTINATION,
            &["e"],
            "cannot inspect output destination: e",
        ),
        (m::PUBLISH_OUTPUT, &["m"], "cannot publish output: m"),
        (m::DUPLICATE_FIELD, &["k"], "duplicate field `k`"),
        (
            m::INTEGER_OUT_OF_RANGE,
            &["42"],
            "integer 42 is outside the supported range",
        ),
        (m::UNKNOWN_OPTION, &["o"], "unknown option `o`"),
        (m::VARIABLE_MISSING, &["n"], "missing variable `n`"),
        (
            m::VARIABLE_NOT_LIST,
            &["n"],
            "variable `n` must be a list of strings",
        ),
        (
            m::VARIABLE_NOT_SCALAR,
            &["n"],
            "variable `n` must be a string, number, or boolean",
        ),
        (m::PLACEHOLDER_INVALID, &["s"], "invalid placeholder in `s`"),
    ];
    for (template, args, expected) in rows {
        let values: Vec<&dyn std::fmt::Display> = args
            .iter()
            .map(|arg| arg as &dyn std::fmt::Display)
            .collect();
        let rendered = sc_error::fill(template, &values);
        assert_eq!(rendered, *expected);
        assert!(!rendered.contains('{'), "{rendered}");
    }
}
