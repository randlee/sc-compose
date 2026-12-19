//! Shared bounded lexical nesting scan; parser-specific block rules stay in their adapters.

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Syntax {
    Json,
    Toml,
    Yaml,
}

#[derive(Default)]
pub(crate) struct Nesting {
    depth: usize,
    quote: Option<(u8, bool)>,
    escaped: bool,
}

impl Nesting {
    pub(crate) fn excessive_depth(
        &mut self,
        text: &str,
        maximum: usize,
        syntax: Syntax,
    ) -> Option<usize> {
        let bytes = text.as_bytes();
        let mut index = 0;
        let mut comment = false;
        while index < bytes.len() {
            let byte = bytes[index];
            if comment {
                comment = byte != b'\n';
            } else if let Some((delimiter, multiline)) = self.quote {
                if multiline && bytes.get(index..index + 3) == Some(&[delimiter; 3]) {
                    self.quote = None;
                    index += 3;
                    continue;
                }
                if self.escaped {
                    self.escaped = false;
                } else if !multiline && delimiter == b'"' && byte == b'\\' {
                    self.escaped = true;
                } else if byte == delimiter {
                    self.quote = None;
                }
            } else {
                match byte {
                    b'"' | b'\'' if byte == b'"' || syntax != Syntax::Json => {
                        let multiline = syntax == Syntax::Toml
                            && bytes.get(index..index + 3) == Some(&[byte; 3]);
                        self.quote = Some((byte, multiline));
                        index += if multiline { 3 } else { 1 };
                        continue;
                    }
                    b'#' if syntax == Syntax::Toml => comment = true,
                    b'{' | b'[' => {
                        self.depth += 1;
                        if self.depth > maximum {
                            return Some(index);
                        }
                    }
                    b'}' | b']' => self.depth = self.depth.saturating_sub(1),
                    _ => {}
                }
            }
            index += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{Nesting, Syntax};
    #[test]
    fn each_syntax_keeps_its_threshold_and_quoted_brackets() {
        for (syntax, source) in [
            (Syntax::Json, r#"["[[[",{}]"#),
            (Syntax::Toml, "value = [[1]] # [[[[["),
            (Syntax::Yaml, "value: ['[[[', []]"),
        ] {
            assert_eq!(Nesting::default().excessive_depth(source, 2, syntax), None);
            assert_eq!(
                Nesting::default().excessive_depth("[[[]]]", 2, syntax),
                Some(2)
            );
        }
    }
    #[test]
    fn each_format_keeps_its_production_threshold() {
        for (syntax, maximum) in [
            (Syntax::Json, crate::render_check::MAX_JSON_NESTING_DEPTH),
            (Syntax::Toml, 64),
            (Syntax::Yaml, 64),
        ] {
            let boundary = format!("{}{}", "[".repeat(maximum), "]".repeat(maximum));
            assert_eq!(
                Nesting::default().excessive_depth(&boundary, maximum, syntax),
                None
            );
            let too_deep = format!("[{boundary}]");
            assert_eq!(
                Nesting::default().excessive_depth(&too_deep, maximum, syntax),
                Some(maximum)
            );
        }
    }

    #[test]
    fn yaml_quote_escape_state_is_retained_between_lines() {
        let mut scanner = Nesting::default();
        assert_eq!(
            scanner.excessive_depth("value: \"text\\", 2, Syntax::Yaml),
            None
        );
        assert_eq!(scanner.excessive_depth("\"[[[", 2, Syntax::Yaml), None);
    }
}
