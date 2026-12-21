fn mask_quoted_literals(expression: &str) -> String {
    let mut quote = crate::template_scanner::QuoteState::default();
    expression
        .chars()
        .map(|character| {
            if quote.consume(character) {
                ' '
            } else {
                character
            }
        })
        .collect()
}


#[cfg(test)]
mod tests {
    #[test]
    fn quoted_literals_mask_escaped_quotes_and_keep_outer_identifiers() {
        let expression = r#"outside + 'inner\'quoted' + "also\"quoted" + final"#;
        let masked = super::mask_quoted_literals(expression);
        assert_eq!(
            masked,
            format!("outside + {} + {} + final", " ".repeat(15), " ".repeat(14))
        );
    }
}
