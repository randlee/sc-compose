pub(crate) fn enum_string<T: serde::Serialize>(value: T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

pub(crate) fn wrap<'a, T: Clone + 'a, U>(
    values: impl IntoIterator<Item = &'a T>,
    convert: impl FnMut(T) -> U,
) -> Vec<U> {
    values.into_iter().cloned().map(convert).collect()
}

pub(crate) fn display_paths(paths: &[std::path::PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|path| path.display().to_string())
        .collect()
}

/// Generates the `#[pymethods]` block of a wrapper whose getters read `self.inner.<name>`.
///
/// Rows: `name: T => clone|copy`, `name => path|fwd_path|paths|enum|opt_enum|opt_path`,
/// `name => wrap(PyX)` (`Vec<PyX>`) and `name => wrap_one(PyX)`. Hand-written items
/// (constructors, `__repr__`, non-trivial getters) go in the optional `extra { .. }`
/// Accessor rows use `method(accessor)`, `method(accessor, owned)`, or
/// `method(wrap(PyX))` / `method(opt_wrap(PyX))`.
///
/// The extra section is needed because `PyO3` allows one `#[pymethods]` block per class without the
/// `multiple-pymethods` feature.
macro_rules! py_getters {
    ($class:ident { $($rows:tt)* } $(extra { $($extra:tt)* })?) => {
        py_getters!(@acc $class [$($($extra)*)?] [] $($rows)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident => composition_sha, $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> Option<String> { self.inner.composition_fingerprint.as_ref().map(|fingerprint| fingerprint.source_sha.to_hex()) }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*]) => {
        #[pymethods]
        impl $c { $($o)* $($e)* }
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident: $t:ty => clone, $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> $t { self.inner.$n.clone() }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident: $t:ty => method($method:ident, owned), $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> $t { self.inner.$method().to_owned() }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident => method(wrap($p:ident)), $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> Vec<$p> { $crate::wire::wrap(self.inner.$n(), |inner| $p { inner }) }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident => method(opt_wrap($p:ident)), $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> Option<$p> { self.inner.$n().cloned().map(|inner| $p { inner }) }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident: $t:ty => method($method:ident), $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> $t { self.inner.$method() }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident: $t:ty => copy, $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> $t { self.inner.$n }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident => path, $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> String { self.inner.$n.display().to_string() }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident => fwd_path, $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> String { sc_composer::to_forward_slash(&self.inner.$n) }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident => opt_path, $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> Option<String> { self.inner.$n.as_ref().map(|path| path.display().to_string()) }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident => paths, $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> Vec<String> { $crate::wire::display_paths(&self.inner.$n) }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident => wire, $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> String { self.inner.$n.wire().to_owned() }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident => enum, $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> String { $crate::wire::enum_string(&self.inner.$n) }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident => opt_enum, $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> Option<String> { self.inner.$n.as_ref().map($crate::wire::enum_string) }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident => wrap($p:ident), $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> Vec<$p> { $crate::wire::wrap(&self.inner.$n, |inner| $p { inner }) }] $($r)*);
    };
    (@acc $c:ident [$($e:tt)*] [$($o:tt)*] $n:ident => wrap_one($p:ident), $($r:tt)*) => {
        py_getters!(@acc $c [$($e)*] [$($o)* #[getter] fn $n(&self) -> $p { $p { inner: self.inner.$n.clone() } }] $($r)*);
    };
}
pub(crate) use py_getters;

/// Inspect a returned error through the same canonical JSON exposed to Python.
#[cfg(test)]
pub(crate) fn error_document(
    py: pyo3::Python<'_>,
    value: &pyo3::Py<pyo3::PyAny>,
) -> Option<serde_json::Value> {
    use pyo3::prelude::*;
    let value = value.bind(py);
    if !value.is_instance_of::<crate::errors::PyScError>() {
        return None;
    }
    let text: String = value.call_method0("to_json").unwrap().extract().unwrap();
    Some(serde_json::from_str(&text).unwrap())
}

#[cfg(test)]
mod tests {
    #[test]
    fn enum_string_retains_wire_values_and_handles_unexpected_serialization() {
        struct Failure;
        impl serde::Serialize for Failure {
            fn serialize<S: serde::Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom("controlled failure"))
            }
        }
        assert_eq!(
            super::enum_string(sc_composer::JsonEscapeMode::Auto),
            "auto"
        );
        assert_eq!(super::enum_string(42), "");
        assert_eq!(super::enum_string(Failure), "");
    }
}
