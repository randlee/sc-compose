//! Helpers for the table tests every adapter keeps.

use std::collections::{HashMap, HashSet};

use crate::Catalog;
use crate::row::{Class, Code};

/// Returns the classes in `classes` that `table` has no entry for.
///
/// Adapters key an outcome table (exit status, exception type) by `Class`;
/// assert the result is empty against the library's `CLASSES`.
#[must_use]
pub fn uncovered_classes<T>(table: &[(Class, T)], classes: &[Class]) -> Vec<Class> {
    classes
        .iter()
        .filter(|class| table.iter().all(|(key, _)| key != *class))
        .copied()
        .collect()
}

/// Returns wire strings that repeat across `lists` without being declared.
///
/// Lists are scanned in order (pass every `ALL` the adapter links). A repeat
/// is allowed only when the later row was declared with `shares` (its
/// `shares_wire` is set). A wire is also reported when a `shares` row has no
/// earlier row with that wire.
#[must_use]
pub fn duplicate_wires(lists: &[&[Code]]) -> Vec<&'static str> {
    let mut seen = HashSet::new();
    let mut bad = Vec::new();
    for code in lists.iter().copied().flatten() {
        let wire = code.wire();
        if seen.insert(wire) == code.shares_wire() {
            bad.push(wire);
        }
    }
    bad
}

/// Returns wires whose catalog row has no corrective hint.
#[must_use]
pub fn empty_hints(lists: &[&[Code]]) -> Vec<&'static str> {
    lists
        .iter()
        .copied()
        .flatten()
        .filter(|code| code.hint().is_empty())
        .map(|code| code.wire())
        .collect()
}

/// Returns the class names that `catalogs` give more than one meaning.
///
/// Classes with one name are the same class, so two libraries that use a name
/// for different things would share an exit status. Pass the `CATALOG` of every
/// declaration an application links and assert the result is empty. A repeated
/// name is accepted only when every description of it is the same and not empty.
#[must_use]
pub fn conflicting_classes(catalogs: &[Catalog]) -> Vec<&'static str> {
    let mut meanings = HashMap::new();
    let mut bad = Vec::new();
    for catalog in catalogs {
        for (class, meaning) in catalog.classes.iter().zip(catalog.class_descriptions) {
            let name = class.name();
            if let Some(first) = meanings.insert(name, meaning)
                && (meaning.is_empty() || first != meaning)
                && !bad.contains(&name)
            {
                bad.push(name);
            }
        }
    }
    bad
}
