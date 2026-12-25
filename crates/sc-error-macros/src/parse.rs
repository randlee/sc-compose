//! Reads the declaration and rejects what cannot work, at the token that is wrong.

use crate::Fault;
use proc_macro::{Delimiter, Ident, Literal, Span, TokenStream, TokenTree};
use std::iter::Peekable;
use std::vec::IntoIter;

/// Names the declaration generates itself, or that cannot be a constructor.
const TAKEN: [&str; 5] = ["ALL", "CLASSES", "CATALOG", "SUPER", "CRATE"];

const TYPES: [&str; 9] = [
    "i32", "i64", "u32", "u64", "usize", "f64", "bool", "str", "ulid",
];

pub struct Table {
    pub root: TokenStream,
    pub classes: Vec<(Ident, Option<Literal>)>,
    pub group: Option<Enum>,
    pub rows: Vec<Row>,
}

pub struct Enum {
    pub attributes: TokenStream,
    pub visibility: TokenStream,
    pub name: Ident,
    pub kind: Option<Ident>,
}

pub struct Row {
    pub name: Ident,
    pub params: Vec<Param>,
    pub wire: Option<Literal>,
    pub shares: Option<Ident>,
    pub class: Ident,
    pub severity: Ident,
    pub message: Literal,
    pub pieces: Vec<Piece>,
    pub hint: Literal,
    pub description: Option<Literal>,
    pub details: Vec<(Ident, Literal)>,
}

pub struct Param {
    pub name: Ident,
    /// The variable that holds it; its name when no class or constructor has that name.
    pub local: Ident,
    /// A supported scalar type; `None` for text.
    pub scalar: Option<Ident>,
    pub label: Option<Literal>,
    pub description: Option<Literal>,
    /// `#[detail]`: in the details only, never in the text.
    pub detail: bool,
}

struct Reader {
    tokens: Peekable<IntoIter<TokenTree>>,
    end: Span,
}

/// Removes the invisible groups that a surrounding `macro_rules!` adds.
fn flatten(stream: TokenStream) -> Vec<TokenTree> {
    let mut out = Vec::new();
    for token in stream {
        match token {
            TokenTree::Group(group) if group.delimiter() == Delimiter::None => {
                out.extend(flatten(group.stream()));
            }
            token => out.push(token),
        }
    }
    out
}

impl Reader {
    fn new(stream: TokenStream, end: Span) -> Self {
        Self {
            tokens: flatten(stream).into_iter().peekable(),
            end,
        }
    }

    fn span(&mut self) -> Span {
        self.tokens.peek().map_or(self.end, TokenTree::span)
    }

    fn fail<T>(&mut self, expected: &str) -> Result<T, Fault> {
        Err((self.span(), format!("expected {expected}")))
    }

    fn eat(&mut self, punct: char) -> bool {
        self.tokens
            .next_if(|token| matches!(token, TokenTree::Punct(p) if p.as_char() == punct))
            .is_some()
    }

    fn word(&mut self, word: &str) -> bool {
        self.tokens
            .next_if(|token| matches!(token, TokenTree::Ident(i) if i.to_string() == word))
            .is_some()
    }

    fn expect(&mut self, puncts: &str) -> Result<(), Fault> {
        for punct in puncts.chars() {
            if !self.eat(punct) {
                return self.fail(&format!("`{puncts}`"));
            }
        }
        Ok(())
    }

    fn ident(&mut self, what: &str) -> Result<Ident, Fault> {
        match self.tokens.next_if(|t| matches!(t, TokenTree::Ident(_))) {
            Some(TokenTree::Ident(ident)) => Ok(ident),
            _ => self.fail(what),
        }
    }

    fn literal(&mut self, what: &str) -> Result<Literal, Fault> {
        match self.tokens.next_if(|t| matches!(t, TokenTree::Literal(_))) {
            Some(TokenTree::Literal(literal)) => {
                string(&literal)?;
                Ok(literal)
            }
            _ => self.fail(what),
        }
    }

    fn group(&mut self, delimiter: Delimiter) -> Option<Self> {
        match self
            .tokens
            .next_if(|t| matches!(t, TokenTree::Group(g) if g.delimiter() == delimiter))
        {
            Some(TokenTree::Group(group)) => Some(Self::new(group.stream(), group.span_close())),
            _ => None,
        }
    }

    /// Reads `item , item , ...` to the end, with an optional last comma.
    fn list<T>(&mut self, item: impl Fn(&mut Self) -> Result<T, Fault>) -> Result<Vec<T>, Fault> {
        let mut out = Vec::new();
        while self.tokens.peek().is_some() {
            out.push(item(self)?);
            if self.tokens.peek().is_some() {
                self.expect(",")?;
            }
        }
        Ok(out)
    }
}

pub fn table(input: TokenStream) -> Result<Table, Fault> {
    let mut reader = Reader::new(input, Span::call_site());
    let Some(root) = reader.group(Delimiter::Parenthesis) else {
        return reader.fail("`sc_error::error_codes!` as the caller");
    };
    if !reader.word("classes") {
        return reader.fail("`classes { NAME = \"meaning\" }` first");
    }
    let Some(mut classes) = reader.group(Delimiter::Brace) else {
        return reader.fail("`{ NAME = \"meaning\" }`");
    };
    let classes = classes.list(|r| {
        let name = r.ident("a class name")?;
        if ["ALL", "CLASSES", "CATALOG"].contains(&plain(&name).as_str()) {
            let message = format!("`{name}` is generated here; use another class name");
            return Err((name.span(), message));
        }
        let meaning = r.eat('=').then(|| r.literal("the meaning of the class"));
        Ok((name, meaning.transpose()?))
    })?;
    let group = group(&mut reader)?;
    let mut rows = Vec::new();
    while reader.tokens.peek().is_some() {
        rows.push(row(&mut reader, &classes, &rows)?);
    }
    Ok(Table {
        root: root.tokens.collect(),
        classes,
        group,
        rows,
    })
}

fn group(reader: &mut Reader) -> Result<Option<Enum>, Fault> {
    let (mut attributes, mut visibility) = (TokenStream::new(), TokenStream::new());
    while let Some(TokenTree::Punct(hash)) = reader
        .tokens
        .next_if(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == '#'))
    {
        let Some(body) = reader.tokens.next() else {
            return reader.fail("an attribute");
        };
        attributes.extend([TokenTree::Punct(hash), body]);
    }
    if let Some(public) = reader.tokens.next_if(|t| t.to_string() == "pub") {
        visibility.extend([public]);
        visibility.extend(reader.tokens.next_if(|t| matches!(t, TokenTree::Group(_))));
    }
    if !reader.word("enum") {
        return if attributes.is_empty() && visibility.is_empty() {
            Ok(None)
        } else {
            reader.fail("`enum Name;`")
        };
    }
    let name = reader.ident("the name of the enum")?;
    let kind = reader
        .word("kind")
        .then(|| reader.ident("the name of the kind enum"));
    reader.expect(";")?;
    Ok(Some(Enum {
        attributes,
        visibility,
        name,
        kind: kind.transpose()?,
    }))
}

/// The names a message offers instead of an unknown one.
fn listed<'a>(names: impl Iterator<Item = &'a Ident>) -> String {
    let names: Vec<_> = names.map(plain).collect();
    if names.is_empty() {
        return "none".into();
    }
    names.join(", ")
}

/// The name as text: `type` for `r#type`.
pub fn plain(name: &Ident) -> String {
    name.to_string().trim_start_matches("r#").to_owned()
}

/// `DEVICE_LOST` as `DeviceLost`.
pub fn variant(name: &str) -> String {
    let words = name.split('_').map(|word| {
        let (first, rest) = word.split_at(word.len().min(1));
        format!("{first}{}", rest.to_ascii_lowercase())
    });
    words.collect()
}

/// Reads a code name; the items made from it must be free in this declaration.
fn code_name(
    reader: &mut Reader,
    classes: &[(Ident, Option<Literal>)],
    earlier: &[Row],
) -> Result<Ident, Fault> {
    if reader.eat('#') {
        return reader.fail("a code name; use `description = \"...\"`, not an attribute or `///`");
    }
    let ident = reader.ident("a code name such as DEVICE_LOST")?;
    let name = ident.to_string();
    if ["pub", "enum"].contains(&name.as_str()) {
        let message = "expected a code name; the `enum` line goes before the first code";
        return Err((ident.span(), message.into()));
    }
    if !segment(&name) {
        let message = format!("`{name}` must be upper case, such as DEVICE_LOST");
        return Err((ident.span(), message));
    }
    let variant_name = variant(&name);
    let constructor = name.to_ascii_lowercase();
    if TAKEN.contains(&name.as_str())
        || variant_name == "Self"
        || classes
            .iter()
            .map(|(class, _)| plain(class))
            .any(|class| class == name || class == constructor)
        || earlier
            .iter()
            .any(|row| variant(&row.name.to_string()) == variant_name)
    {
        let message = format!(
            "`{name}` clashes with another generated name; rename it, and use a `wire` clause to keep its text"
        );
        return Err((ident.span(), message));
    }
    Ok(ident)
}

/// Reads a class name; it must be declared in `classes`.
fn class(reader: &mut Reader, classes: &[(Ident, Option<Literal>)]) -> Result<Ident, Fault> {
    let class = reader.ident("a class")?;
    if !classes
        .iter()
        .any(|(known, _)| known.to_string() == class.to_string())
    {
        let known = listed(classes.iter().map(|(known, _)| known));
        let message = format!("`{class}` is not declared in `classes`; it has: {known}");
        return Err((class.span(), message));
    }
    Ok(class)
}

/// Reads `wire "TEXT"` or `shares NAME`, and rejects a text an earlier row already has.
fn code_text(
    reader: &mut Reader,
    name: &Ident,
    earlier: &[Row],
) -> Result<(Option<Literal>, Option<Ident>), Fault> {
    let wire = reader
        .word("wire")
        .then(|| reader.literal("the code's text"));
    let wire = wire.transpose()?;
    if let Some(literal) = &wire
        && !string(literal)?.split('.').all(segment)
    {
        let message = "a code's text is upper-case segments of A-Z, 0-9 and _, joined by `.`, each starting with a letter";
        return Err((literal.span(), message.into()));
    }
    let shares = reader
        .word("shares")
        .then(|| reader.ident("an earlier code"));
    let shares = shares.transpose()?;
    if let Some(base) = &shares {
        if wire.is_some() {
            return Err((base.span(), "use `wire` or `shares`, not both".into()));
        }
        if !earlier
            .iter()
            .any(|row| row.name.to_string() == base.to_string())
        {
            return Err((base.span(), format!("`{base}` is not an earlier code here")));
        }
    }
    if shares.is_none() {
        let code = wire.as_ref().map_or_else(|| Ok(name.to_string()), string)?;
        for other in earlier.iter().filter(|other| other.shares.is_none()) {
            if other
                .wire
                .as_ref()
                .map_or_else(|| Ok(other.name.to_string()), string)?
                == code
            {
                let message = format!(
                    "`{}` already has the text \"{code}\"; use `shares {}` if that is meant",
                    other.name, other.name
                );
                return Err((name.span(), message));
            }
        }
    }
    Ok((wire, shares))
}

fn row(
    reader: &mut Reader,
    classes: &[(Ident, Option<Literal>)],
    earlier: &[Row],
) -> Result<Row, Fault> {
    let name = code_name(reader, classes, earlier)?;
    let params = match reader.group(Delimiter::Parenthesis) {
        Some(mut params) => params.list(|r| param(r, &name, classes))?,
        None => Vec::new(),
    };
    let (wire, shares) = code_text(reader, &name, earlier)?;
    if reader.word("as") {
        return reader
            .fail("`=>`; delete `as` and this name, the constructor is the lower-case code name");
    }
    reader.expect("=>")?;
    let class = class(reader, classes)?;
    reader.expect(",")?;
    let severity = reader.ident("`Error`, `Warning` or `Info`")?;
    if !["Error", "Warning", "Info"].contains(&severity.to_string().as_str()) {
        return Err((
            severity.span(),
            "expected `Error`, `Warning` or `Info`".into(),
        ));
    }
    reader.expect(",")?;
    let message = reader.literal("the message")?;
    let pieces = template(&message, &name, &params)?;
    reader.expect(",")?;
    let hint = reader.literal("the hint")?;
    let hinted = template(&hint, &name, &params)?;
    shown(&params, &pieces, &hinted)?;
    let (mut description, mut details) = (None, None);
    while reader.eat(',') {
        if description.is_none() && reader.word("description") {
            reader.expect("=")?;
            description = Some(reader.literal("the description")?);
        } else if details.is_none() && reader.word("details") {
            let Some(mut body) = reader.group(Delimiter::Brace) else {
                return reader.fail("`{ key: \"value\" }`");
            };
            details = Some(body.list(|r| {
                let key = r.ident("a key")?;
                r.expect(":")?;
                Ok((key, r.literal("a value")?))
            })?);
        } else {
            return reader.fail("`description = \"...\"` or `details { ... }`, each once");
        }
    }
    reader.expect(";")?;
    Ok(Row {
        name,
        params,
        wire,
        shares,
        class,
        severity,
        message,
        pieces,
        hint,
        description,
        details: details.unwrap_or_default(),
    })
}

/// Every parameter is in the text, or marked `#[detail]`; never both.
fn shown(params: &[Param], message: &[Piece], hint: &[Piece]) -> Result<(), Fault> {
    for Param { name, detail, .. } in params {
        let shown = names(message, name) || names(hint, name);
        if shown == *detail {
            let problem = if shown {
                "is in the message or the hint; delete its `#[detail]`"
            } else {
                "appears in neither the message nor the hint; if it belongs in the details only, write `#[detail]` before it"
            };
            return Err((name.span(), format!("`{name}` {problem}")));
        }
    }
    Ok(())
}

fn param(
    reader: &mut Reader,
    code: &Ident,
    classes: &[(Ident, Option<Literal>)],
) -> Result<Param, Fault> {
    let detail = reader.eat('#');
    if detail
        && !reader
            .group(Delimiter::Bracket)
            .is_some_and(|mut body| body.word("detail") && body.tokens.peek().is_none())
    {
        return reader.fail("`#[detail]` before the parameter");
    }
    let name = reader.ident("a parameter name")?;
    let (mut scalar, mut label) = (None, None);
    if reader.eat(':') {
        if let Some(TokenTree::Literal(_)) = reader.tokens.peek() {
            label = Some(reader.literal("a label")?);
        } else {
            let expected = format!("one of {}, or a label in quotes", TYPES.join(", "));
            let found = reader.ident(&expected)?;
            if !TYPES.contains(&found.to_string().as_str()) {
                return Err((found.span(), format!("expected {expected}")));
            }
            scalar = Some(found);
        }
    }
    if detail && scalar.is_none() {
        let message = format!("`{name}` needs a type, such as i32 or str, to be in the details");
        return Err((name.span(), message));
    }
    let description = reader.eat('=').then(|| reader.literal("a description"));
    // A variable cannot have the name of a constant (a class), and would hide the constructor.
    let local = if classes
        .iter()
        .any(|(class, _)| plain(class) == plain(&name))
        || code.to_string().to_ascii_lowercase() == plain(&name)
    {
        Ident::new(&format!("{}_", plain(&name)), name.span())
    } else {
        name.clone()
    };
    Ok(Param {
        name,
        local,
        scalar,
        label,
        description: description.transpose()?,
        detail,
    })
}

/// True for `[A-Z][A-Z0-9_]*`.
fn segment(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_uppercase())
        && text
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// A template split into plain text and `{parameter}` names.
pub enum Piece {
    Text(String),
    Name(String),
}

/// Splits a template by the rules of `sc_error::fill`: `{{` and `}}` are braces,
/// and brace text that is not `{identifier}` stays as it is.
fn pieces(text: &str) -> Vec<Piece> {
    let (mut out, mut plain, mut rest) = (Vec::new(), String::new(), text);
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("{{").or_else(|| rest.strip_prefix("}}")) {
            plain.push(c);
            rest = after;
        } else if let Some((name, after)) = rest
            .strip_prefix('{')
            .and_then(|open| open.split_once('}'))
            .filter(|(name, _)| identifier(name))
        {
            out.push(Piece::Text(std::mem::take(&mut plain)));
            out.push(Piece::Name(name.to_owned()));
            rest = after;
        } else {
            plain.push(c);
            rest = rest.strip_prefix(c).unwrap_or_default();
        }
    }
    out.push(Piece::Text(plain));
    out
}

fn identifier(name: &str) -> bool {
    name.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
        && name.chars().all(|c| c == '_' || c.is_ascii_alphanumeric())
}

/// The template's pieces, each name checked against the row's parameters.
fn template(literal: &Literal, row: &Ident, params: &[Param]) -> Result<Vec<Piece>, Fault> {
    let pieces = pieces(&string(literal)?);
    for piece in &pieces {
        if let Piece::Name(name) = piece
            && !params.iter().any(|param| plain(&param.name) == *name)
        {
            let known = listed(params.iter().map(|p| &p.name));
            let message = format!("`{{{name}}}` is not a parameter of {row}; it has: {known}");
            return Err((literal.span(), message));
        }
    }
    Ok(pieces)
}

pub fn names(pieces: &[Piece], name: &Ident) -> bool {
    let name = plain(name);
    pieces
        .iter()
        .any(|piece| matches!(piece, Piece::Name(used) if *used == name))
}

/// The value of a string literal.
fn string(literal: &Literal) -> Result<String, Fault> {
    let source = literal.to_string();
    let fault = || (literal.span(), "expected a string in quotes".to_owned());
    if let Some(raw) = source.strip_prefix('r') {
        let raw = raw.trim_matches('#');
        let raw = raw.strip_prefix('"').and_then(|raw| raw.strip_suffix('"'));
        return raw.map(str::to_owned).ok_or_else(fault);
    }
    let body = source
        .strip_prefix('"')
        .and_then(|body| body.strip_suffix('"'));
    let mut chars = body.ok_or_else(fault)?.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('u') => {
                let hex: String = chars.by_ref().skip(1).take_while(|c| *c != '}').collect();
                let code = u32::from_str_radix(&hex.replace('_', ""), 16).ok();
                out.push(code.and_then(char::from_u32).ok_or_else(fault)?);
            }
            Some('x') => {
                let hex: String = chars.by_ref().take(2).collect();
                let code = u8::from_str_radix(&hex, 16).ok().ok_or_else(fault)?;
                out.push(char::from(code));
            }
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('0') => out.push('\0'),
            Some('\n') => {
                while chars.clone().next().is_some_and(char::is_whitespace) {
                    chars.next();
                }
            }
            Some(other) => out.push(other),
            None => return Err(fault()),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{Piece, pieces, segment};

    fn split(text: &str) -> (String, Vec<String>) {
        let (mut plain, mut names) = (String::new(), Vec::new());
        for piece in pieces(text) {
            match piece {
                Piece::Text(text) => plain.push_str(&text),
                Piece::Name(name) => {
                    plain.push('*');
                    names.push(name);
                }
            }
        }
        (plain, names)
    }

    #[test]
    fn only_an_identifier_in_braces_is_a_parameter() {
        for (template, plain, names) in [
            (
                "bad {token} at {line}",
                "bad * at *",
                &["token", "line"][..],
            ),
            ("{a} and {a}", "* and *", &["a", "a"]),
            ("length {1,32} for {a}", "length {1,32} for *", &["a"]),
            ("{} {a b} {9a} {open", "{} {a b} {9a} {open", &[]),
            (
                "literal {{name}} is {name}",
                "literal {name} is *",
                &["name"],
            ),
            ("}} {a} }", "} * }", &["a"]),
            ("{open {a}", "{open *", &["a"]),
            ("{{{a}}}", "{*}", &["a"]),
            ("é{_x1}é", "é*é", &["_x1"]),
            ("", "", &[]),
        ] {
            let (found, used) = split(template);
            assert_eq!(
                (found.as_str(), used),
                (plain, names.iter().map(ToString::to_string).collect()),
                "{template}"
            );
        }
    }

    #[test]
    fn code_text_is_dotted_upper_case_segments() {
        let valid = |wire: &str| wire.split('.').all(segment);
        for wire in ["A", "A_", "A1_B", "DEVICE.LOST", "A.B.C2"] {
            assert!(valid(wire), "{wire}");
        }
        for wire in [
            "", ".", "A.", ".A", "A..B", "1A", "_A", "A.1", "A._", "a", "A.b", "A-B", "É",
        ] {
            assert!(!valid(wire), "{wire}");
        }
    }
}
