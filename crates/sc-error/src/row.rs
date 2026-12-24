//! Declared rows: classes, severities and codes, compared by identity.

use core::fmt;
use core::hash::{Hash, Hasher};

/// A declared error class; one `static` row per class gives it identity.
#[derive(Debug)]
pub struct ClassRow {
    /// Class name, for example `RESOLVE`.
    pub name: &'static str,
}

/// An error class declared by a library; the row address is its identity.
///
/// Two `Class` values are equal when they point at the same row, so copies
/// compare equal and two classes that share a name do not. Adapters key exit
/// and exception tables by `Class`.
#[derive(Clone, Copy)]
pub struct Class(&'static ClassRow);

impl Class {
    /// Wraps a `static` row. The row must be a `static`, never a `const`.
    #[must_use]
    pub const fn new(row: &'static ClassRow) -> Self {
        Self(row)
    }

    /// Returns the class name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.0.name
    }
}

impl PartialEq for Class {
    fn eq(&self, other: &Self) -> bool {
        core::ptr::eq(self.0, other.0)
    }
}

impl Eq for Class {}

impl Hash for Class {
    fn hash<H: Hasher>(&self, state: &mut H) {
        core::ptr::hash(self.0, state);
    }
}

impl fmt::Debug for Class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Class({})", self.0.name)
    }
}

impl fmt::Display for Class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.name)
    }
}

/// How serious a code is; notices are `Warning` or `Info` rows, not a class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    /// The operation failed.
    Error,
    /// The operation continued; the caller should look.
    Warning,
    /// Informational notice.
    Info,
}

impl Severity {
    /// Returns the lower-case catalog spelling: `error`, `warning` or `info`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One declared code: wire spelling, class, severity, templates, placeholders.
#[derive(Debug)]
pub struct CodeRow {
    /// Stable wire spelling, for example `GRAPH_CYCLE`.
    pub wire: &'static str,
    /// Class the code belongs to.
    pub class: Class,
    /// Severity of the code.
    pub severity: Severity,
    /// Message template; see [`fill`](crate::fill) for the placeholder rules.
    pub message: &'static str,
    /// Hint template, same rules; may be empty.
    pub hint: &'static str,
    /// Placeholder names in declaration order; `Error::new` args follow it.
    pub params: &'static [&'static str],
    /// Static structured details shared by every occurrence of the code.
    pub details: &'static [(&'static str, &'static str)],
    /// True for a declared variant that reuses another row's wire string.
    pub shares_wire: bool,
}

/// A declared error code; the row address is its identity.
///
/// Equality and hashing use the row address, so copies compare equal and two
/// rows with the same wire string do not.
#[derive(Clone, Copy)]
pub struct Code(&'static CodeRow);

impl Code {
    /// Wraps a `static` row. The row must be a `static`, never a `const`.
    #[must_use]
    pub const fn new(row: &'static CodeRow) -> Self {
        Self(row)
    }

    /// Returns the wire spelling.
    #[must_use]
    pub const fn wire(self) -> &'static str {
        self.0.wire
    }

    /// Returns the class declared on the row.
    #[must_use]
    pub const fn class(self) -> Class {
        self.0.class
    }

    /// Returns the severity.
    #[must_use]
    pub const fn severity(self) -> Severity {
        self.0.severity
    }

    /// Returns the message template.
    #[must_use]
    pub const fn message(self) -> &'static str {
        self.0.message
    }

    /// Returns the hint template.
    #[must_use]
    pub const fn hint(self) -> &'static str {
        self.0.hint
    }

    /// Returns static structured details declared on the row.
    #[must_use]
    pub const fn details(self) -> &'static [(&'static str, &'static str)] {
        self.0.details
    }

    /// True when the row is a declared variant sharing an earlier row's wire.
    #[must_use]
    pub const fn shares_wire(self) -> bool {
        self.0.shares_wire
    }

    /// True when both values are the same declared row.
    ///
    /// Only the crate that declares both can use this, to tell a `shares`
    /// variant from its base. Everywhere else they are the same code.
    #[must_use]
    pub fn same_row(self, other: Self) -> bool {
        core::ptr::eq(self.0, other.0)
    }

    /// Returns the placeholder names in declaration order.
    #[must_use]
    pub const fn params(self) -> &'static [&'static str] {
        self.0.params
    }
}

impl PartialEq for Code {
    fn eq(&self, other: &Self) -> bool {
        core::ptr::eq(self.0, other.0)
    }
}

impl Eq for Code {}

impl Hash for Code {
    fn hash<H: Hasher>(&self, state: &mut H) {
        core::ptr::hash(self.0, state);
    }
}

impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Code({})", self.0.wire)
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.wire)
    }
}
