//! The generator behind `sc_error::error_codes!`. Depend on `sc-error`, not on this crate.

mod emit;
mod parse;

use proc_macro::{Span, TokenStream};

/// A rejected declaration: where it is, and what to change.
type Fault = (Span, String);

/// Expands `($crate) <declaration>`; called by `sc_error::error_codes!` only.
#[doc(hidden)]
#[proc_macro]
pub fn error_codes(input: TokenStream) -> TokenStream {
    parse::table(input)
        .and_then(|table| emit::table(&table))
        .unwrap_or_else(|(span, message)| {
            emit::fill(
                "::core::compile_error! { $m }",
                &[("m", emit::text(&message))],
            )
            .into_iter()
            .map(|mut token| {
                token.set_span(span);
                token
            })
            .collect()
        })
}
