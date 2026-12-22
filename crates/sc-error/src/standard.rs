//! Standard cross-product failures and corrective guidance.

crate::error_codes! {
    classes { INTERNAL = "An unexpected internal failure, including a panic caught at an adapter boundary.", ARGUMENT = "An argument does not satisfy the stated input contract.", IO = "A filesystem operation failed at the path in details.", USAGE = "The invocation violates the tool's usage contract." }
    ERR_INTERNAL as err_internal(detail: "text" = "The internal failure's message, or the text of a panic caught at an adapter boundary.") => INTERNAL, Error,
        "internal error: {detail}", "This is a bug in the tool, not in your input. Retry once; if it repeats, report the message and the command that caused it.",
        description = "An unexpected internal failure, including a panic caught at an adapter boundary.";
    ERR_ARGUMENT as err_argument(name, expected, given) => ARGUMENT, Error,
        "argument `{name}` must be {expected}; got {given}", "Pass `{name}` as {expected}.",
        description = "An argument does not satisfy the stated input contract.";
    ERR_IO as err_io(detail: "text" = "What failed to be accessed, with the path.") => IO, Error,
        "I/O failed: {detail}", "Check that the path in details exists, is the right kind of file and is readable or writable by this user, then retry.",
        description = "A filesystem operation failed at the path in details; the cause carries the operating-system failure.";
    ERR_USAGE as err_usage(detail: "text" = "The usage problem the argument parser or the command reports.") => USAGE, Error,
        "usage error: {detail}", "Correct the arguments the message names; the command's usage text lists the valid ones.",
        description = "The requested invocation violates the tool's usage contract.";
}
