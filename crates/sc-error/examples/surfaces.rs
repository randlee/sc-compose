//! One library failure sent unchanged across adapter surfaces.

use sc_error::{Error, standard};

fn library() -> Error {
    Error::argument("format", "json or yaml", "xml")
        .with_hint("Select a supported format for this request.")
}

fn main() {
    let error = library();
    let document = error.to_json();
    let cli_exit = if error.class() == standard::INTERNAL {
        2
    } else {
        3
    };
    println!("CLI --json (exit {cli_exit}): {document}");
    // A Python ScError getter returns these same fields from this same document.
    println!("Python ScError.document: {document}");
    let http_status = if error.class() == standard::INTERNAL {
        500
    } else {
        400
    };
    println!("HTTP {http_status} body: {document}");
}
