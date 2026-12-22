use std::error::Error as StdError;

pub(crate) fn append_source_chain(message: &mut String, error: &dyn StdError) {
    let mut source = error.source();
    while let Some(cause) = source {
        message.push_str(": ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }
}
