//! Every message template renders the text its former `format!` produced.

#[cfg(test)]
mod tests {
    use std::fmt::Display;

    use crate::messages as m;

    /// `(template, sample arguments, text the former format! produced)`.
    #[rustfmt::skip]
    const ROWS: &[(&str, &[&str], &str)] = &[
        (m::COULD_NOT_REMOVE, &["<path>", "<error>"], "could not remove staging directory <path>: <error>"),
        (m::RECONCILE_WITH_BD, &["<ids>"], "reconcile with bd show <ids> before pouring again"),
        (m::BD_DEP_ADD, &["<shell_quote>", "<shell_quote2>", "<shell_quote3>"], "bd dep add <shell_quote> <shell_quote2> --type <shell_quote3>"),
        (m::THE_EXISTING_GRAPH, &["<reason>", "<revision>"], "The existing graph conflicts because <reason>: <revision>. Run sc-compose bead repour FORMULA --root ROOT (or sc-compose bead repour --request REQUEST for an attachment) with the original target to apply the intended revision."),
        (m::PARENT_DIRECTORY_FOR, &["<parent_display>", "<public_path_display>"], "parent directory `<parent_display>` for `<public_path_display>` must exist"),
        (m::PARENT_MUST_BE, &["<public_path_display>"], "parent `<public_path_display>` must be a directory"),
        (m::APPLIED_OF_WRITES, &["<cause>", "<applied>", "<total>", "<total2>"], "<cause>; applied <applied> of <total> writes, <total2> pending; rerun the same command to finish"),
        (m::READ_BACK_FAILED, &["<cause>"], "read-back failed after writes: <cause>"),
        (m::RELATIONS_JSON, &["<stem>"], "<stem>.relations.json"),
        (m::UNKNOWN_OPTION, &["<option>"], "unknown option `<option>`"),
        (m::MISSING_VARIABLE, &["<name>"], "missing variable `<name>`"),
        (m::VARIABLE_MUST_BE, &["<name>"], "variable `<name>` must be a list of strings"),
        (m::INVALID_PLACEHOLDER_IN, &["<source>"], "invalid placeholder in `<source>`"),
        (m::MISSING_VARIABLE_2, &["<name>"], "missing variable `<name>`"),
        (m::VARIABLE_MUST_BE_2, &["<name>"], "variable `<name>` must be a string, number, or boolean"),
        (m::CANNOT_INSPECT_OUTPUT, &["<error>"], "cannot inspect output destination: <error>"),
        (m::SC_COMPOSE, &["<name>"], ".<name>.sc-compose-"),
        (m::DUPLICATE_FIELD, &["<key>"], "duplicate field `<key>`"),
        (m::FORMULA_NAME, &["<error>"], "formula_name: <error>"),
        (m::CANNOT_PUBLISH_OUTPUT, &["<message>"], "cannot publish output: <message>"),
        (m::BD_DELETE, &["<error>"], "bd delete -- <error>"),
    ];

    #[test]
    fn templates_render_their_former_format_output() {
        for (template, args, expected) in ROWS {
            let args: Vec<&dyn Display> = args.iter().map(|arg| arg as &dyn Display).collect();
            assert_eq!(sc_composer::fill(template, &args), *expected);
        }
    }
}
