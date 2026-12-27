//! Writes the code, class, constructor, catalog and enum items of a declaration.

use crate::Fault;
use crate::parse::{self, Enum, Param, Piece, Row, Table, names};
use proc_macro::{Group, Ident, Literal, TokenStream, TokenTree};

/// Replaces each `$name` in `template` with its tokens.
pub fn fill(template: &str, values: &[(&str, TokenStream)]) -> TokenStream {
    let parsed = template.parse().unwrap_or_default();
    substitute(parsed, values)
}

fn substitute(stream: TokenStream, values: &[(&str, TokenStream)]) -> TokenStream {
    let mut out = TokenStream::new();
    let mut tokens = stream.into_iter().peekable();
    while let Some(token) = tokens.next() {
        match token {
            TokenTree::Punct(dollar) if dollar.as_char() == '$' => {
                let name = tokens
                    .next()
                    .map(|name| name.to_string())
                    .unwrap_or_default();
                let value = values.iter().find(|(key, _)| *key == name);
                out.extend(value.map(|(_, tokens)| tokens.clone()));
            }
            TokenTree::Group(group) => {
                let mut filled = Group::new(group.delimiter(), substitute(group.stream(), values));
                filled.set_span(group.span());
                out.extend([TokenTree::Group(filled)]);
            }
            token => out.extend([token]),
        }
    }
    out
}

pub fn text(value: &str) -> TokenStream {
    literal(&Literal::string(value))
}

fn literal(value: &Literal) -> TokenStream {
    TokenTree::Literal(value.clone()).into()
}

fn optional(value: Option<&Literal>) -> TokenStream {
    value.map_or_else(|| text(""), literal)
}

fn ident(value: &Ident) -> TokenStream {
    TokenTree::Ident(value.clone()).into()
}

fn variant(name: &Ident) -> TokenStream {
    ident(&Ident::new(&parse::variant(&name.to_string()), name.span()))
}

pub fn table(table: &Table) -> Result<TokenStream, Fault> {
    let root = &table.root;
    let mut out = TokenStream::new();
    let (mut names, mut meanings, mut codes, mut entries) = (
        TokenStream::new(),
        TokenStream::new(),
        TokenStream::new(),
        TokenStream::new(),
    );
    for (name, meaning) in &table.classes {
        let values = [
            ("c", root.clone()),
            ("name", ident(name)),
            ("text", text(&parse::plain(name))),
            ("doc", text(&format!("Class `{name}`."))),
            ("meaning", optional(meaning.as_ref())),
        ];
        out.extend(fill(
            "#[doc = $doc] pub const $name: $c::Class = {
                static __ROW: $c::__private::ClassRow = $c::__private::ClassRow { name: $text };
                $c::__private::class(&__ROW)
            };",
            &values,
        ));
        names.extend(fill("$name,", &values));
        meanings.extend(fill("$meaning,", &values));
    }
    for row in &table.rows {
        let values = values(root, row);
        out.extend(fill(ROW, &values));
        codes.extend(fill("$name,", &values));
        entries.extend(fill(
            "$c::__private::entry($name, ::core::module_path!(), $description, &[$placeholders]),",
            &values,
        ));
    }
    if let Some(group) = &table.group {
        out.extend(errors(root, group, &table.rows)?);
    }
    out.extend(fill(
        "/// Every declared code, in declaration order.
        pub const ALL: &[$c::Code] = &[$codes];
        /// Every declared class, in declaration order.
        pub const CLASSES: &[$c::Class] = &[$names];
        /// Catalog data for documentation tooling; writes no file.
        pub const CATALOG: $c::Catalog = $c::__private::catalog(
            ::core::env!(\"CARGO_PKG_NAME\"), ::core::env!(\"CARGO_PKG_VERSION\"),
            CLASSES, &[$meanings], &[$entries],
        );",
        &[
            ("c", root.clone()),
            ("codes", codes),
            ("names", names),
            ("meanings", meanings),
            ("entries", entries),
        ],
    ));
    Ok(out)
}

const ROW: &str = "
    #[doc = $doc] pub const $name: $c::Code = {
        static __ROW: $c::__private::CodeRow = $c::__private::CodeRow {
            wire: $wire, class: $class, severity: $c::Severity::$severity,
            message: $message, hint: $hint, params: &[$param_texts],
            details: &[$details], shares_wire: $shares,
        };
        $c::__private::code(&__ROW)
    };
    #[doc = $built]
    #[allow(clippy::needless_pass_by_value, reason = \"generated; callers pass temporaries\")]
    pub fn $ctor($inputs) -> $c::Error { $c::__private::error($name, [$args]) }";

fn values(root: &TokenStream, row: &Row) -> Vec<(&'static str, TokenStream)> {
    let name = row.name.to_string();
    let message = row.message.to_string();
    // Raw, so that a code such as LOOP has a constructor too.
    let ctor = Ident::new_raw(&name.to_ascii_lowercase(), row.name.span());
    let wire = match (&row.wire, &row.shares) {
        (Some(wire), _) => literal(wire),
        (None, Some(base)) => fill("$base.wire()", &[("base", ident(base))]),
        (None, None) => text(&name),
    };
    let shares = Ident::new(&row.shares.is_some().to_string(), row.name.span());
    let each = |template: &str| -> TokenStream {
        row.params
            .iter()
            .flat_map(|param| fill(template, &param_values(root, param)))
            .collect()
    };
    let details = row.details.iter().flat_map(|(key, value)| {
        fill(
            "($k, $v),",
            &[("k", text(&parse::plain(key))), ("v", literal(value))],
        )
    });
    vec![
        ("c", root.clone()),
        ("name", ident(&row.name)),
        ("ctor", ident(&ctor)),
        ("variant", variant(&row.name)),
        ("doc", text(&format!("Code `{name}`: {message}"))),
        ("built", text(&format!("Builds `{name}`: {message}"))),
        ("wire", wire),
        ("shares", ident(&shares)),
        ("class", ident(&row.class)),
        ("severity", ident(&row.severity)),
        ("message", literal(&row.message)),
        ("hint", literal(&row.hint)),
        ("description", optional(row.description.as_ref())),
        ("details", details.collect()),
        ("param_texts", each("$text,")),
        ("inputs", each("$local: $input,")),
        ("args", each("$arg,")),
        (
            "placeholders",
            each("$c::__private::placeholder($text, $label, $description),"),
        ),
        ("fields", each("#[doc = $about] $name: $field,")),
        ("binds", row.params.iter().flat_map(bind).collect()),
        ("names", each("$local,")),
    ]
}

/// The parameter's field in a pattern: `slot`, or `status: status_`.
fn bind(param: &Param) -> TokenStream {
    let (name, local) = (ident(&param.name), ident(&param.local));
    let template = if name.to_string() == local.to_string() {
        "$name,"
    } else {
        "$name: $local,"
    };
    fill(template, &[("name", name), ("local", local)])
}

fn param_values(root: &TokenStream, param: &Param) -> Vec<(&'static str, TokenStream)> {
    let c = ("c", root.clone());
    let name = ("name", ident(&param.name));
    let local = ("local", ident(&param.local));
    let (input, field) = match param.scalar.as_ref().map(Ident::to_string).as_deref() {
        None => ("impl ::core::fmt::Display", "&'a ::core::primitive::str"),
        Some("str") => (
            "&'static ::core::primitive::str",
            "&'static ::core::primitive::str",
        ),
        Some("ulid") => ("$c::Ulid", "$c::Ulid"),
        Some(_) => ("::core::primitive::$t", "::core::primitive::$t"),
    };
    let t = ("t", param.scalar.as_ref().map(ident).unwrap_or_default());
    let arg = if param.scalar.is_some() {
        "<$c::Arg as ::core::convert::From<_>>::from($local)"
    } else {
        "$c::Arg::display($local)"
    };
    let label = param
        .scalar
        .as_ref()
        .map(|scalar| text(&scalar.to_string()));
    let about = param.description.as_ref().map_or_else(
        || text(&format!("The value of `{}`.", parse::plain(&param.name))),
        literal,
    );
    vec![
        c.clone(),
        name,
        local.clone(),
        ("input", fill(input, &[c.clone(), t.clone()])),
        ("field", fill(field, &[c.clone(), t])),
        ("arg", fill(arg, &[c, local])),
        ("text", text(&parse::plain(&param.name))),
        (
            "label",
            label.unwrap_or_else(|| optional(param.label.as_ref())),
        ),
        ("description", optional(param.description.as_ref())),
        ("about", about),
    ]
}

/// The fields of one variant, each read back from the error by position.
fn reads(root: &TokenStream, row: &Row) -> TokenStream {
    row.params
        .iter()
        .enumerate()
        .flat_map(|(at, param)| {
            let at = TokenTree::Literal(Literal::usize_unsuffixed(at)).into();
            let is_str = param
                .scalar
                .as_ref()
                .is_some_and(|scalar| scalar.to_string() == "str");
            let read = if is_str {
                "$n: $c::__private::arg_static(__error, $at)?,"
            } else {
                "$n: $c::__private::arg(__error, $at)?,"
            };
            fill(
                read,
                &[("n", ident(&param.name)), ("c", root.clone()), ("at", at)],
            )
        })
        .collect()
}

/// The attributes for the enum, and those for its kind enum.
fn attributes(group: &Enum, rows: &[Row]) -> Result<(TokenStream, TokenStream), Fault> {
    // The kind enum has its own derives, so it takes only what describes the set.
    let (mut attributes, mut described) = (TokenStream::new(), TokenStream::new());
    let mut tokens = group.attributes.clone().into_iter();
    while let (Some(hash), Some(body)) = (tokens.next(), tokens.next()) {
        if body.to_string() == "[no_alloc]" {
            never_allocates(rows)?;
        } else {
            let text = body.to_string();
            if ["[doc", "[non_exhaustive", "[allow"]
                .iter()
                .any(|kept| text.starts_with(kept))
            {
                described.extend([hash.clone(), body.clone()]);
            }
            attributes.extend([hash, body]);
        }
    }
    Ok((attributes, described))
}

/// The enum with one variant per row, and its conversions.
fn errors(root: &TokenStream, group: &Enum, rows: &[Row]) -> Result<TokenStream, Fault> {
    let (attributes, described) = attributes(group, rows)?;
    let borrows = rows
        .iter()
        .flat_map(|row| &row.params)
        .any(|param| param.scalar.is_none());
    let life = if borrows { "<'a>" } else { "" };
    let [
        mut variants,
        mut code,
        mut read,
        mut show,
        mut convert,
        mut kinds,
    ] = [(); 6].map(|()| TokenStream::new());
    for (index, row) in rows.iter().enumerate() {
        let mut values = values(root, row);
        let shown = row.params.iter().filter(|p| names(&row.pieces, &p.name));
        values.push(("shown", shown.flat_map(bind).collect()));
        let (format, written) = format(row);
        values.push(("format", format));
        values.push(("written", written));
        values.push(("reads", reads(root, row)));
        values.push((
            "index",
            TokenTree::Literal(Literal::usize_unsuffixed(index)).into(),
        ));
        variants.extend(fill("#[doc = $doc] $variant { $fields },", &values));
        code.extend(fill("Self::$variant { .. } => $name,", &values));
        read.extend(fill("$index => Self::$variant { $reads },", &values));
        show.extend(fill(
            "Self::$variant { $shown .. } => ::core::write!(__out, $format, $written),",
            &values,
        ));
        convert.extend(fill("$group::$variant { $binds } => $ctor($names),", &{
            values.push(("group", ident(&group.name)));
            values
        }));
        if row.shares.is_none() {
            kinds.extend(fill(
                "$v = $n,",
                &[("v", variant(&row.name)), ("n", ident(&row.name))],
            ));
        }
    }
    let mut values = vec![
        ("c", root.clone()),
        ("attributes", attributes),
        ("vis", group.visibility.clone()),
        ("group", ident(&group.name)),
        ("life", fill(life, &[])),
        ("variants", variants),
        ("code", code),
        ("read", read),
        ("show", show),
        ("convert", convert),
        ("kinds", kinds),
    ];
    let mut out = fill(ERRORS, &values);
    if let Some(kind) = &group.kind {
        values.extend([("kind", ident(kind)), ("described", described)]);
        out.extend(fill("$c::error_group! { $described #[allow(clippy::enum_variant_names)] $vis enum $kind covers ALL { $kinds } }", &values));
    }
    Ok(out)
}

const ERRORS: &str = "
    $attributes
    #[derive(::core::clone::Clone, ::core::marker::Copy, ::core::fmt::Debug, ::core::cmp::PartialEq)]
    #[allow(clippy::enum_variant_names, reason = \"generated; the names follow the codes\")]
    $vis enum $group $life { $variants }

    #[allow(dead_code, reason = \"generated; a library may not use every method\")]
    impl<'a> $group $life {
        /// Returns the code.
        #[must_use]
        pub const fn code(&self) -> $c::Code { match self { $code } }

        /// Reads the error's values; `None` when it is not one of these errors.
        #[must_use]
        pub fn of(__error: &'a $c::Error) -> ::core::option::Option<Self> {
            ::core::option::Option::Some(match $c::__private::position(__error.code(), ALL)? {
                $read
                _ => return ::core::option::Option::None,
            })
        }
    }

    impl<'a> ::core::fmt::Display for $group $life {
        fn fmt(&self, __out: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
            match *self { $show }
        }
    }

    impl<'a> ::core::error::Error for $group $life {}

    impl<'a> ::core::convert::From<$group $life> for $c::Error {
        fn from(__error: $group $life) -> Self { match __error { $convert } }
    }";

/// The message as a format string with its arguments in order.
fn format(row: &Row) -> (TokenStream, TokenStream) {
    let (mut format, mut written) = (String::new(), TokenStream::new());
    for piece in &row.pieces {
        match piece {
            Piece::Text(plain) => {
                format.push_str(&plain.replace('{', "{{").replace('}', "}}"));
            }
            Piece::Name(name) => {
                format.push_str("{}");
                let param = row
                    .params
                    .iter()
                    .find(|param| parse::plain(&param.name) == *name);
                written.extend(param.map(|p| fill("$n,", &[("n", ident(&p.local))])));
            }
        }
    }
    (text(&format), written)
}

/// `#[no_alloc]`: every row must fit in an `Error` without a heap allocation.
fn never_allocates(rows: &[Row]) -> Result<(), Fault> {
    for row in rows {
        if let Some(text) = row.params.iter().find(|param| param.scalar.is_none()) {
            let message = format!(
                "`{}` is text, which allocates; `no_alloc` needs a type such as i32 or str",
                text.name
            );
            return Err((text.name.span(), message));
        }
        if let Some(third) = row.params.get(2) {
            let message = format!(
                "{} has more than two parameters, which allocates; `no_alloc` allows two",
                row.name
            );
            return Err((third.name.span(), message));
        }
    }
    Ok(())
}
