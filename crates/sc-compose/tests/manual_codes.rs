//! Manual code names refer to linked catalog rows.
#[test]
fn manual_pages_name_only_catalog_codes() {
    let wires: std::collections::BTreeSet<_> = [
        sc_error::standard::ALL,
        sc_composer::codes::ALL,
        sc_compose_config::codes::ALL,
        sc_composer_beads::codes::ALL,
    ]
    .into_iter()
    .flatten()
    .map(|code| code.wire())
    .collect();
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/manual")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "md") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for (start, _) in text.match_indices("ERR_") {
            let code = text[start..]
                .split(|character: char| {
                    !character.is_ascii_uppercase()
                        && !character.is_ascii_digit()
                        && character != '_'
                })
                .next()
                .unwrap();
            assert!(
                wires.contains(code),
                "{} names unknown code {code}",
                path.display()
            );
        }
    }
}
