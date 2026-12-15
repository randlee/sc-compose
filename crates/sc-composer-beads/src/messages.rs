//! Data-only constants: error and diagnostic message templates. `{name}`
//! placeholders are filled by `sc_composer::fill`.

pub(crate) const COULD_NOT_REMOVE: &str = "could not remove staging directory {0}: {1}";
pub(crate) const RECONCILE_WITH_BD: &str = "reconcile with bd show {0} before pouring again";
pub(crate) const BD_DEP_ADD: &str = "bd dep add {0} {1} --type {2}";
pub(crate) const THE_EXISTING_GRAPH: &str = "The existing graph conflicts because {0}: {1}. Run sc-compose bead repour FORMULA --root ROOT (or sc-compose bead repour --request REQUEST for an attachment) with the original target to apply the intended revision.";
pub(crate) const PARENT_DIRECTORY_FOR: &str = "parent directory `{0}` for `{1}` must exist";
pub(crate) const PARENT_MUST_BE: &str = "parent `{0}` must be a directory";
pub(crate) const APPLIED_OF_WRITES: &str =
    "{0}; applied {1} of {2} writes, {3} pending; rerun the same command to finish";
pub(crate) const READ_BACK_FAILED: &str = "read-back failed after writes: {0}";
pub(crate) const RELATIONS_JSON: &str = "{0}.relations.json";
pub(crate) const UNKNOWN_OPTION: &str = "unknown option `{0}`";
pub(crate) const MISSING_VARIABLE: &str = "missing variable `{0}`";
pub(crate) const VARIABLE_MUST_BE: &str = "variable `{0}` must be a list of strings";
pub(crate) const INVALID_PLACEHOLDER_IN: &str = "invalid placeholder in `{0}`";
pub(crate) const MISSING_VARIABLE_2: &str = "missing variable `{0}`";
pub(crate) const VARIABLE_MUST_BE_2: &str = "variable `{0}` must be a string, number, or boolean";
pub(crate) const CANNOT_INSPECT_OUTPUT: &str = "cannot inspect output destination: {0}";
pub(crate) const SC_COMPOSE: &str = ".{0}.sc-compose-";
pub(crate) const DUPLICATE_FIELD: &str = "duplicate field `{0}`";
pub(crate) const FORMULA_NAME: &str = "formula_name: {0}";
pub(crate) const CANNOT_PUBLISH_OUTPUT: &str = "cannot publish output: {0}";
pub(crate) const BD_DELETE: &str = "bd delete -- {0}";
