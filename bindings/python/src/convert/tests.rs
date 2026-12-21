#![cfg(test)]

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple};
use sc_composer::ConfiningRoot;
use std::path::PathBuf;

use super::{
    extract_allowed_roots, extract_string_map, extract_var_map, json_to_py, py_to_json_value_for,
};
use crate::fs_fixture::temp_root;
use crate::types::PyConfiningRoot;

fn py_error_details(py: Python<'_>, err: &PyErr) -> (String, String, Option<String>) {
    let exc = err.value(py);
    (
        exc.get_type().name().unwrap().to_string(),
        exc.getattr("message").unwrap().extract::<String>().unwrap(),
        exc.getattr("code")
            .unwrap()
            .extract::<Option<String>>()
            .unwrap(),
    )
}

#[test]
fn py_value_round_trips_nested_json_shapes() {
    Python::initialize();
    Python::attach(|py| {
        let dict = PyDict::new(py);
        dict.set_item("flag", true).unwrap();
        dict.set_item("items", vec!["a", "b"]).unwrap();

        let nested = PyDict::new(py);
        nested.set_item("count", 3).unwrap();
        dict.set_item("nested", nested).unwrap();

        let json = py_to_json_value_for(None, dict.as_any()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "flag": true,
                "items": ["a", "b"],
                "nested": {"count": 3},
            })
        );

        let roundtrip =
            py_to_json_value_for(None, json_to_py(py, &json).unwrap().bind(py)).unwrap();
        assert_eq!(roundtrip, json);
    });
}

#[test]
fn extract_allowed_roots_accepts_pathlike_and_wrapper_instances() {
    Python::initialize();
    Python::attach(|py| {
        let first_root = temp_root("allowed-roots-a");
        let second_root = temp_root("allowed-roots-b");
        let pathlib = py.import("pathlib").unwrap();
        let second_path = pathlib
            .getattr("Path")
            .unwrap()
            .call1((second_root.display().to_string(),))
            .unwrap();
        let wrapped = Py::new(
            py,
            PyConfiningRoot {
                inner: ConfiningRoot::new(&first_root).unwrap(),
            },
        )
        .unwrap();
        let roots = PyList::empty(py);
        roots.append(wrapped.bind(py)).unwrap();
        roots.append(second_path).unwrap();

        let extracted =
            extract_allowed_roots("ComposePolicy.allowed_roots", Some(roots.as_any())).unwrap();

        assert_eq!(extracted.len(), 2);
        assert_eq!(extracted[0].as_path(), first_root.canonicalize().unwrap());
        assert_eq!(extracted[1].as_path(), second_root.canonicalize().unwrap());
    });
}

#[test]
fn extract_allowed_roots_rejects_unconfinable_paths() {
    Python::initialize();
    Python::attach(|py| {
        let root = temp_root("missing");
        let missing = root.join("not-created");
        let roots = PyList::empty(py);
        roots.append(missing.display().to_string()).unwrap();

        let failure =
            extract_allowed_roots("ComposePolicy.allowed_roots", Some(roots.as_any())).unwrap_err();
        let legacy: PyErr = match &failure {
            super::Fail::Error(error) => crate::errors::compose_error_to_pyerr(error.clone()),
            super::Fail::Raise(_) => panic!("expected native error"),
        };
        let (ty, _, code) = py_error_details(py, &legacy);
        assert_eq!(ty, "ScComposeError");
        assert_eq!(code.as_deref(), Some("ERR_IO"));
        let super::Fail::Error(error) = failure else {
            panic!("expected native error");
        };
        assert_eq!(error.code().wire(), "ERR_IO");
        assert!(error.message().contains("not-created"));
    });
}

#[test]
fn extract_string_map_rejects_non_dict_and_accepts_recursive_values() {
    Python::initialize();
    Python::attach(|py| {
        let list = PyList::empty(py);
        let failure = extract_string_map(list.as_any()).unwrap_err();
        let legacy: PyErr = match &failure {
            super::Fail::Error(error) => crate::errors::compose_error_to_pyerr(error.clone()),
            super::Fail::Raise(_) => panic!("expected native error"),
        };
        let (ty, _, code) = py_error_details(py, &legacy);
        assert_eq!(ty, "ScComposeError");
        assert_eq!(code.as_deref(), Some("ERR_ARGUMENT"));
        let super::Fail::Error(error) = failure else {
            panic!("expected native error");
        };
        assert_eq!(error.code().wire(), "ERR_ARGUMENT");
        assert!(error.message().contains("context"));

        let dict = PyDict::new(py);
        dict.set_item("nested", vec![vec!["nope"]]).unwrap();
        let extracted = extract_string_map(dict.as_any()).unwrap();
        assert_eq!(
            extracted.get("nested"),
            Some(&serde_json::json!([["nope"]]))
        );
    });
}

#[test]
fn parse_and_extract_helpers_keep_library_errors_as_values() {
    use super::{Fail, extract_pass_configs, extract_profile_name, extract_supporting_templates};
    use crate::enums::{parse_json_escape_mode, parse_profile_kind, parse_runtime_kind};
    use sc_composer::{JsonEscapeMode, ProfileKind, ProfileName, RuntimeKind};
    fn native(failure: Fail) -> sc_error::Error {
        let Fail::Error(error) = failure else {
            panic!("expected native error")
        };
        error
    }
    Python::initialize();
    Python::attach(|py| {
        let bad = pyo3::types::PyString::new(py, "bogus");
        let empty = pyo3::types::PyString::new(py, "");
        let expected =
            sc_composer::parse_enum("runtime kind", "bogus", RuntimeKind::ALL).unwrap_err();
        assert_eq!(
            native(parse_runtime_kind(bad.as_any()).unwrap_err()).to_json(),
            expected.to_json()
        );
        let expected =
            sc_composer::parse_enum("profile kind", "bogus", ProfileKind::ALL).unwrap_err();
        assert_eq!(
            native(parse_profile_kind(bad.as_any()).unwrap_err()).to_json(),
            expected.to_json()
        );
        let expected =
            sc_composer::parse_enum("JSON escape mode", "bogus", JsonEscapeMode::ALL).unwrap_err();
        assert_eq!(
            native(parse_json_escape_mode("bogus").unwrap_err()).to_json(),
            expected.to_json()
        );
        let expected = ProfileName::new("").unwrap_err();
        assert_eq!(
            native(extract_profile_name(empty.as_any()).unwrap_err()).to_json(),
            expected.to_json()
        );
        let values = PyList::new(py, [1]).unwrap();
        assert_eq!(
            native(
                extract_pass_configs("ComposePolicy.passes", Some(values.as_any())).unwrap_err()
            )
            .code()
            .wire(),
            "ERR_ARGUMENT"
        );
        assert_eq!(
            native(
                extract_supporting_templates(
                    "LoadedTemplateRequest.supporting_templates",
                    Some(values.as_any())
                )
                .unwrap_err()
            )
            .code()
            .wire(),
            "ERR_ARGUMENT"
        );
    });
}

#[test]
fn extract_json_context_accepts_recursive_arrays() {
    Python::initialize();
    Python::attach(|py| {
        let dict = PyDict::new(py);
        dict.set_item("items", vec![vec!["nope"]]).unwrap();

        let extracted = py_to_json_value_for(None, dict.as_any()).unwrap();
        assert_eq!(extracted, serde_json::json!({"items": [["nope"]]}));
    });
}

#[test]
fn py_to_json_value_rejects_non_string_object_keys_non_finite_and_unsupported_types() {
    Python::initialize();
    Python::attach(|py| {
        let dict = PyDict::new(py);
        dict.set_item(7, "value").unwrap();
        let (ty, _, code) = py_error_details(
            py,
            &py_to_json_value_for(None, dict.as_any())
                .unwrap_err()
                .into(),
        );
        assert_eq!(ty, "ScComposeError");
        assert_eq!(code.as_deref(), Some("ERR_ARGUMENT"));

        let inf = py
            .eval(pyo3::ffi::c_str!("float('inf')"), None, None)
            .unwrap();
        let (ty, _, code) =
            py_error_details(py, &py_to_json_value_for(None, &inf).unwrap_err().into());
        assert_eq!(ty, "ScComposeError");
        assert_eq!(code.as_deref(), Some("ERR_ARGUMENT"));

        let complex = py
            .eval(pyo3::ffi::c_str!("complex(1, 2)"), None, None)
            .unwrap();
        let (ty, _, code) = py_error_details(
            py,
            &py_to_json_value_for(None, &complex).unwrap_err().into(),
        );
        assert_eq!(ty, "ScComposeError");
        assert_eq!(code.as_deref(), Some("ERR_ARGUMENT"));
    });
}

#[test]
fn py_to_json_value_accepts_mappings_and_list_tuple_sequences_only() {
    Python::initialize();
    Python::attach(|py| {
        let dict = PyDict::new(py);
        dict.set_item("answer", 42).unwrap();
        let proxy = py
            .import("types")
            .unwrap()
            .getattr("MappingProxyType")
            .unwrap()
            .call1((dict,))
            .unwrap();
        assert_eq!(
            py_to_json_value_for(None, &proxy).unwrap(),
            serde_json::json!({"answer": 42})
        );
        assert_eq!(
            py_to_json_value_for(None, &PyTuple::new(py, ["x", "y"]).unwrap()).unwrap(),
            serde_json::json!(["x", "y"])
        );

        let assert_unsupported = |value: &Bound<'_, PyAny>| {
            let (ty, _, code) =
                py_error_details(py, &py_to_json_value_for(None, value).unwrap_err().into());
            assert_eq!(ty, "ScComposeError");
            assert_eq!(code.as_deref(), Some("ERR_ARGUMENT"));
        };
        assert_unsupported(
            &py.eval(pyo3::ffi::c_str!("iter([1, 2])"), None, None)
                .unwrap(),
        );
        assert_unsupported(&py.eval(pyo3::ffi::c_str!("range(2)"), None, None).unwrap());
        assert_unsupported(&py.eval(pyo3::ffi::c_str!("2**100"), None, None).unwrap());
        assert_unsupported(&py.eval(pyo3::ffi::c_str!("-(2**100)"), None, None).unwrap());
    });
}

#[test]
fn py_to_json_value_bounds_depth_and_rejects_cycles_with_a_typed_error() {
    Python::initialize();
    Python::attach(|py| {
        let cycle = PyList::empty(py);
        cycle.append(cycle.as_any()).unwrap();
        let (ty, _, code) = py_error_details(
            py,
            &py_to_json_value_for(None, cycle.as_any())
                .unwrap_err()
                .into(),
        );
        assert_eq!(ty, "ScComposeError");
        assert_eq!(code.as_deref(), Some("ERR_ARGUMENT"));

        let mut nested = pyo3::types::PyInt::new(py, 0).into_any();
        for _ in 0..=sc_composer::render_check::MAX_JSON_NESTING_DEPTH {
            let parent = PyList::empty(py);
            parent.append(&nested).unwrap();
            nested = parent.into_any();
        }
        let (ty, _, code) =
            py_error_details(py, &py_to_json_value_for(None, &nested).unwrap_err().into());
        assert_eq!(ty, "ScComposeError");
        assert_eq!(code.as_deref(), Some("ERR_ARGUMENT"));
    });
}

#[test]
fn extract_var_map_rejects_invalid_variable_names() {
    Python::initialize();
    Python::attach(|py| {
        let dict = PyDict::new(py);
        dict.set_item("", "value").unwrap();

        let failure =
            extract_var_map("ComposeRequest.vars_input", Some(dict.as_any())).unwrap_err();
        let super::Fail::Error(error) = failure else {
            panic!("expected the library's coded variable-name error");
        };
        assert_eq!(error.class(), sc_error::standard::ARGUMENT);
        assert_eq!(error.code().wire(), "ERR_ARGUMENT");
        let expected = sc_composer::VariableName::new("").unwrap_err();
        assert_eq!(error.to_json(), expected.to_json());
    });
}

#[test]
fn extract_pass_contexts_preserves_the_coded_library_variable_error() {
    Python::initialize();
    Python::attach(|py| {
        let contexts = py
            .eval(pyo3::ffi::c_str!("[(1, {'': 'value'})]"), None, None)
            .unwrap();
        let failure = super::extract_pass_contexts("render_all.contexts", &contexts).unwrap_err();
        let super::Fail::Error(error) = failure else {
            panic!("expected the nested library error to remain coded");
        };
        let expected = sc_composer::VariableName::new("").unwrap_err();
        assert_eq!(error.to_json(), expected.to_json());
    });
}

#[test]
fn filesystem_path_conversion_keeps_non_unicode_code_units() {
    Python::initialize();
    Python::attach(|py| {
        let path = py
            .import("pathlib")
            .unwrap()
            .getattr("Path")
            .unwrap()
            .call1(("input-",))
            .unwrap();
        let suffix = py
            .import("builtins")
            .unwrap()
            .getattr("chr")
            .unwrap()
            .call1((0xdcff,))
            .unwrap();
        let source = path.call_method1("with_name", (suffix,)).unwrap();
        let converted = source.extract::<PathBuf>().unwrap();
        let round_trip = converted.into_pyobject(py).unwrap();
        assert!(round_trip.as_any().eq(&source).unwrap());
    });
}

fn full_argument_document(failure: super::Fail, id: &str, given: &str, cause_prefix: &str) {
    let super::Fail::Error(error) = failure else {
        panic!("expected argument error value");
    };
    let row = super::arguments::params()
        .iter()
        .find(|row| row.id == id)
        .unwrap();
    let cause = std::error::Error::source(&error).unwrap().to_string();
    assert!(cause.starts_with(cause_prefix), "{cause}");
    assert!(!error.message().contains(&cause));
    let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(
        document,
        serde_json::json!({
            "schema":"sc-error/1", "code":"ERR_ARGUMENT", "class":"ARGUMENT", "severity":"error",
            "message":format!("argument `{}` must be {}; got {given}", row.name, row.expected),
            "details":{"argument":{"name":row.name,"expected":row.expected,"given":given}},
            "hints":[format!("Pass `{}` as {}.", row.name, row.expected)],
            "cause":[{"message":cause}]
        })
    );
}

#[test]
fn typed_converter_returns_complete_argument_documents_for_integer_ranges() {
    Python::initialize();
    Python::attach(|py| {
        for (id, bits) in [
            ("ComposePolicy.max_include_depth", 16),
            ("PassConfig.pass_number", 8),
        ] {
            for (expression, given) in [("-1", "-1"), ("2**70", "1180591620717411303424")] {
                let expression = std::ffi::CString::new(expression).unwrap();
                let value = py.eval(&expression, None, None).unwrap();
                let failure = if bits == 16 {
                    super::arg::<u16>(id, &value).unwrap_err()
                } else {
                    super::arg::<u8>(id, &value).unwrap_err()
                };
                full_argument_document(failure, id, given, "OverflowError:");
            }
        }
        let value = 7_i32.into_pyobject(py).unwrap().into_any();
        full_argument_document(
            super::arg::<String>("VariableName.value", &value).unwrap_err(),
            "VariableName.value",
            "int",
            "TypeError:",
        );
    });
}

#[test]
fn json_converter_preserves_integer_range_and_runtime_mapping_errors_as_values() {
    Python::initialize();
    Python::attach(|py| {
        let integer = py.eval(pyo3::ffi::c_str!("2**100"), None, None).unwrap();
        full_argument_document(
            super::py_to_json_value_for(None, &integer).unwrap_err(),
            "value.integer",
            "1267650600228229401496703205376",
            "OverflowError:",
        );
        let mapping = py.eval(pyo3::ffi::c_str!("type('Broken', (), {'__class__': property(lambda self: (_ for _ in ()).throw(RuntimeError('controlled mapping check')))})()"), None, None).unwrap();
        full_argument_document(
            super::py_to_json_value_for(None, &mapping).unwrap_err(),
            "value.mapping",
            "Broken",
            "RuntimeError: controlled mapping check",
        );
    });
}

#[test]
fn argument_exceptions_preserve_interrupts_and_memory_but_reclassify_recursion() {
    Python::initialize();
    Python::attach(|py| {
        for name in [
            "KeyboardInterrupt",
            "SystemExit",
            "MemoryError",
            "RecursionError",
            "GeneratorExit",
            "TypeError",
        ] {
            let module = PyModule::from_code(py, &std::ffi::CString::new(format!("class Broken:\n def __fspath__(self):\n  raise {name}('controlled protocol failure')\nvalue = Broken()\n")).unwrap(), pyo3::ffi::c_str!("argument_test.py"), pyo3::ffi::c_str!("argument_test")).unwrap();
            let value = module.getattr("value").unwrap();
            let failure = super::arg::<PathBuf>("ConfiningRoot.path", &value).unwrap_err();
            if ["KeyboardInterrupt", "SystemExit", "MemoryError"].contains(&name) {
                let super::Fail::Raise(error) = failure else {
                    panic!("{name} must pass through");
                };
                assert_eq!(error.get_type(py).name().unwrap(), name);
                assert_eq!(
                    error.value(py).str().unwrap().extract::<String>().unwrap(),
                    "controlled protocol failure"
                );
            } else {
                full_argument_document(
                    failure,
                    "ConfiningRoot.path",
                    "Broken",
                    &format!("{name}: controlled protocol failure"),
                );
            }
        }
    });
}

fn argument_call_ids() -> std::collections::BTreeSet<String> {
    fn visit(path: &std::path::Path, ids: &mut std::collections::BTreeSet<String>) {
        for entry in std::fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(&path, ids);
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap();
            if source.trim_start().starts_with("#![cfg(test)]") {
                continue;
            }
            let production = source.split("#[cfg(test)]").next().unwrap();
            let mut quotes = production.match_indices('"');
            while let Some((start, _)) = quotes.next() {
                let Some((end, _)) = quotes.next() else {
                    break;
                };
                let id = &production[start + 1..end];
                if !id.contains('.')
                    || !id
                        .bytes()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == b'_' || ch == b'.')
                {
                    continue;
                }
                let before = &production[..start];
                let Some(open) = before.rfind('(') else {
                    continue;
                };
                let head = before[..open].trim_end();
                if [
                    "arg",
                    "arg_or",
                    "arg_error",
                    "py_to_json_value_for",
                    "extract_pass_contexts",
                    "extract_variable_names",
                    "arg_opt",
                    "outer.unwrap_or",
                    "collect_optional",
                    "extract_var_map",
                    "extract_allowed_roots",
                    "extract_pass_configs",
                    "extract_supporting_templates",
                ]
                .iter()
                .any(|name| {
                    head.ends_with(name)
                        || head
                            .rfind(&format!("{name}::<"))
                            .is_some_and(|at| !head[at..].contains([')', '{', ';']))
                }) {
                    ids.insert(id.to_owned());
                }
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut ids = std::collections::BTreeSet::new();
    visit(&root, &mut ids);
    ids
}

#[test]
fn every_arg_call_names_a_row() {
    let rows: std::collections::BTreeSet<_> = super::arguments::params()
        .iter()
        .map(|row| row.id.clone())
        .collect();
    assert_eq!(
        rows.len(),
        super::arguments::params().len(),
        "unique row ids"
    );
    for id in argument_call_ids() {
        assert!(rows.contains(&id), "argument call has no row: {id}");
    }
}

#[test]
fn every_row_has_a_call_site() {
    let calls = argument_call_ids();
    for row in super::arguments::params() {
        assert!(
            calls.contains(&row.id),
            "row has no production call: {}",
            row.id
        );
        assert!(
            !row.wrong.is_empty(),
            "behavioral counterexample for {}",
            row.id
        );
    }
}

#[test]
fn bounded_integer_repr_is_attempted_once_and_ordinary_repr_errors_are_arguments() {
    Python::initialize();
    Python::attach(|py| {
        let module = PyModule::from_code(py, pyo3::ffi::c_str!("calls = 0\nclass Broken(int):\n def __repr__(self):\n  global calls\n  calls += 1\n  raise RuntimeError('controlled repr failure')\nvalue = Broken(2**70)\n"), pyo3::ffi::c_str!("repr_test.py"), pyo3::ffi::c_str!("repr_test")).unwrap();
        let value = module.getattr("value").unwrap();
        full_argument_document(
            super::arg::<u16>("ComposePolicy.max_include_depth", &value).unwrap_err(),
            "ComposePolicy.max_include_depth",
            "Broken",
            "RuntimeError: controlled repr failure",
        );
        assert_eq!(
            module.getattr("calls").unwrap().extract::<usize>().unwrap(),
            1
        );
        let huge = py.eval(pyo3::ffi::c_str!("2**200"), None, None).unwrap();
        let repr = huge.repr().unwrap().extract::<String>().unwrap();
        let given = format!("{}...", repr.chars().take(40).collect::<String>());
        full_argument_document(
            super::arg::<u16>("ComposePolicy.max_include_depth", &huge).unwrap_err(),
            "ComposePolicy.max_include_depth",
            &given,
            "OverflowError:",
        );
    });
}

fn collect_arguments<'py, T: pyo3::conversion::FromPyObjectOwned<'py>>(
    id: &'static str,
    value: Option<&Bound<'py, PyAny>>,
) -> Result<Vec<T>, super::Fail> {
    super::collect_optional(id, value, |value| super::arg(id, value))
}

#[test]
fn caller_parameter_names_survive_shared_container_conversions() {
    Python::initialize();
    Python::attach(|py| {
        let value = 42_i32.into_pyobject(py).unwrap().into_any();
        for id in [
            "ComposeRequest.vars_input",
            "ComposeRequest.vars_env",
            "ComposeRequest.vars_defaults",
            "PassConfig.defaults",
        ] {
            full_argument_document(
                super::arg::<Bound<'_, PyDict>>(id, &value).unwrap_err(),
                id,
                "int",
                "TypeError:",
            );
        }
        // Both public entry points and union converters share this iterator boundary.
        for id in [
            "PassConfig.required_variables",
            "extract_variables.include",
            "extract_variables.exclude",
        ] {
            full_argument_document(
                collect_arguments::<String>(id, Some(&value)).unwrap_err(),
                id,
                "int",
                "TypeError:",
            );
        }
        full_argument_document(
            collect_arguments::<PathBuf>("ComposePolicy.allowed_roots", Some(&value)).unwrap_err(),
            "ComposePolicy.allowed_roots",
            "int",
            "TypeError:",
        );
        full_argument_document(
            collect_arguments::<PyRef<'_, crate::types::PyPassConfig>>(
                "ComposePolicy.passes",
                Some(&value),
            )
            .unwrap_err(),
            "ComposePolicy.passes",
            "int",
            "TypeError:",
        );
        full_argument_document(
            collect_arguments::<PyRef<'_, crate::types::PyNamedTemplateAsset>>(
                "LoadedTemplateRequest.supporting_templates",
                Some(&value),
            )
            .unwrap_err(),
            "LoadedTemplateRequest.supporting_templates",
            "int",
            "TypeError:",
        );
    });
}

#[test]
fn exception_stringification_propagates_secondary_specials_without_retry() {
    Python::initialize();
    Python::attach(|py| {
        for name in ["KeyboardInterrupt", "SystemExit", "MemoryError"] {
            let source = std::ffi::CString::new(format!("calls = 0\nsentinel = {name}('controlled secondary')\nclass OriginalError(Exception):\n def __str__(self):\n  global calls\n  calls += 1\n  raise sentinel\nclass Broken:\n def __fspath__(self):\n  raise OriginalError()\nvalue = Broken()\n")).unwrap();
            let module = PyModule::from_code(
                py,
                &source,
                pyo3::ffi::c_str!("str_test.py"),
                pyo3::ffi::c_str!("str_test"),
            )
            .unwrap();
            let value = module.getattr("value").unwrap();
            let failure = super::arg::<PathBuf>("ConfiningRoot.path", &value).unwrap_err();
            let super::Fail::Raise(error) = failure else {
                panic!("secondary special must pass through");
            };
            assert!(error.value(py).is(module.getattr("sentinel").unwrap()));
            assert_eq!(
                module.getattr("calls").unwrap().extract::<usize>().unwrap(),
                1
            );
        }
    });
}

#[test]
fn ordinary_exception_stringification_failure_records_only_native_type_names() {
    Python::initialize();
    Python::attach(|py| {
        let module = PyModule::from_code(py, pyo3::ffi::c_str!("original_calls = 0\nsecondary_calls = 0\nclass SecondaryError(RuntimeError):\n def __str__(self):\n  global secondary_calls\n  secondary_calls += 1\n  raise MemoryError('must not stringify the secondary error')\nclass OriginalError(Exception):\n def __str__(self):\n  global original_calls\n  original_calls += 1\n  raise SecondaryError()\nclass Broken:\n def __fspath__(self):\n  raise OriginalError()\nvalue = Broken()\n"), pyo3::ffi::c_str!("str_test.py"), pyo3::ffi::c_str!("str_test")).unwrap();
        let value = module.getattr("value").unwrap();
        let failure = super::arg::<PathBuf>("ConfiningRoot.path", &value).unwrap_err();
        full_argument_document(
            failure,
            "ConfiningRoot.path",
            "Broken",
            "OriginalError: __str__ raised SecondaryError",
        );
        assert_eq!(
            module
                .getattr("original_calls")
                .unwrap()
                .extract::<usize>()
                .unwrap(),
            1
        );
        assert_eq!(
            module
                .getattr("secondary_calls")
                .unwrap()
                .extract::<usize>()
                .unwrap(),
            0
        );
    });
}

#[test]
fn invalid_variable_names_keep_each_callers_identity_in_the_full_error_document() {
    Python::initialize();
    Python::attach(|py| {
        for (name, outer, item) in [
            (
                "include",
                "extract_variables.include",
                "extract_variables.include.item",
            ),
            (
                "exclude",
                "extract_variables.exclude",
                "extract_variables.exclude.item",
            ),
            (
                "required_variables",
                "PassConfig.required_variables",
                "convert.variable_names.item",
            ),
        ] {
            for given in ["", "bad/name", "has space"] {
                let names = PyList::new(py, [given]).unwrap();
                let failure =
                    super::extract_variable_names(outer, item, Some(names.as_any())).unwrap_err();
                let super::Fail::Error(error) = failure else {
                    panic!("expected the library's named argument error");
                };
                let expected =
                    "a non-empty name containing only ASCII letters, digits, '.', '_' or '-'";
                let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
                assert_eq!(
                    document,
                    serde_json::json!({
                        "schema":"sc-error/1", "code":"ERR_ARGUMENT", "class":"ARGUMENT", "severity":"error",
                        "message":format!("argument `{name}` must be {expected}; got {given}"),
                        "details":{"argument":{"name":name,"expected":expected,"given":given}},
                        "hints":[format!("Pass `{name}` as {expected}.")], "cause":[]
                    })
                );
            }
        }
    });
}

#[test]
fn argument_type_metadata_bypasses_hostile_metaclass_hooks() {
    Python::initialize();
    Python::attach(|py| {
        for name in [
            "RuntimeError",
            "KeyboardInterrupt",
            "SystemExit",
            "MemoryError",
        ] {
            let source = std::ffi::CString::new(format!("metadata_calls = 0\nclass HostileMeta(type):\n def __getattribute__(cls, name):\n  if name in ('__name__', '__qualname__'):\n   global metadata_calls\n   metadata_calls += 1\n   raise {name}('metadata must not be requested dynamically')\n  return type.__getattribute__(cls, name)\nclass Value(metaclass=HostileMeta):\n pass\nvalue = Value()\n")).unwrap();
            let module = PyModule::from_code(
                py,
                &source,
                pyo3::ffi::c_str!("metadata_test.py"),
                pyo3::ffi::c_str!("metadata_test"),
            )
            .unwrap();
            let value = module.getattr("value").unwrap();
            full_argument_document(
                super::arg::<PathBuf>("ConfiningRoot.path", &value).unwrap_err(),
                "ConfiningRoot.path",
                "Value",
                "TypeError:",
            );
            assert_eq!(
                module
                    .getattr("metadata_calls")
                    .unwrap()
                    .extract::<usize>()
                    .unwrap(),
                0
            );
        }
    });
}

#[test]
fn both_exception_type_names_bypass_hostile_metaclasses_without_extra_str_calls() {
    Python::initialize();
    Python::attach(|py| {
        for name in [
            "RuntimeError",
            "KeyboardInterrupt",
            "SystemExit",
            "MemoryError",
        ] {
            for fallback in [false, true] {
                let action = if fallback {
                    "raise SecondaryError()"
                } else {
                    "return 'controlled original text'"
                };
                let source = std::ffi::CString::new(format!("metadata_calls = 0\noriginal_calls = 0\nsecondary_calls = 0\nclass HostileMeta(type):\n def __getattribute__(cls, name):\n  if name in ('__name__', '__qualname__'):\n   global metadata_calls\n   metadata_calls += 1\n   raise {name}('metadata must not be requested dynamically')\n  return type.__getattribute__(cls, name)\nclass SecondaryError(RuntimeError, metaclass=HostileMeta):\n def __str__(self):\n  global secondary_calls\n  secondary_calls += 1\n  raise MemoryError('secondary str must not run')\nclass OriginalError(Exception, metaclass=HostileMeta):\n def __str__(self):\n  global original_calls\n  original_calls += 1\n  {action}\nclass Value:\n def __fspath__(self):\n  raise OriginalError()\nvalue = Value()\n")).unwrap();
                let module = PyModule::from_code(
                    py,
                    &source,
                    pyo3::ffi::c_str!("metadata_test.py"),
                    pyo3::ffi::c_str!("metadata_test"),
                )
                .unwrap();
                let value = module.getattr("value").unwrap();
                let failure = super::arg::<PathBuf>("ConfiningRoot.path", &value).unwrap_err();
                let expected = if fallback {
                    "OriginalError: __str__ raised SecondaryError"
                } else {
                    "OriginalError: controlled original text"
                };
                if let super::Fail::Error(error) = &failure {
                    assert_eq!(
                        std::error::Error::source(error).unwrap().to_string(),
                        expected
                    );
                }
                full_argument_document(failure, "ConfiningRoot.path", "Value", expected);
                for (counter, expected) in [
                    ("metadata_calls", 0),
                    ("original_calls", 1),
                    ("secondary_calls", 0),
                ] {
                    assert_eq!(
                        module.getattr(counter).unwrap().extract::<usize>().unwrap(),
                        expected
                    );
                }
            }
        }
    });
}

#[test]
fn numeric_conversion_precedes_containers_without_dynamic_type_probes() {
    Python::initialize();
    Python::attach(|py| {
        let module = PyModule::from_code(py, pyo3::ffi::c_str!("events = []\nclass HidingMeta(type):\n def __getattribute__(cls, name):\n  if name in ('__float__', '__index__', '__mro__', '__dict__'):\n   events.append('metadata')\n   raise AttributeError(name)\n  return type.__getattribute__(cls, name)\nclass Number(metaclass=HidingMeta):\n def __float__(self):\n  events.append('float')\n  return 2.5\nclass NumericMapping(dict, metaclass=HidingMeta):\n def __float__(self):\n  events.append('float')\n  return 2.5\n def items(self):\n  raise AssertionError('numeric mapping must not be iterated')\nclass Index(metaclass=HidingMeta):\n def __index__(self):\n  events.append('index')\n  return 7\n"), pyo3::ffi::c_str!("numeric_test.py"), pyo3::ffi::c_str!("numeric_test")).unwrap();
        for (class, expected, event) in [
            ("Number", serde_json::json!(2.5), "float"),
            ("NumericMapping", serde_json::json!(2.5), "float"),
            ("Index", serde_json::json!(7.0), "index"),
        ] {
            module
                .getattr("events")
                .unwrap()
                .call_method0("clear")
                .unwrap();
            let value = module.getattr(class).unwrap().call0().unwrap();
            assert_eq!(super::py_to_json_value_for(None, &value).unwrap(), expected);
            assert_eq!(
                module
                    .getattr("events")
                    .unwrap()
                    .extract::<Vec<String>>()
                    .unwrap(),
                [event]
            );
        }
        for (expression, expected) in [
            ("'2.5'", serde_json::json!("2.5")),
            ("{'name': [1, 2]}", serde_json::json!({"name":[1,2]})),
            (
                "['2.5', {'x': True}]",
                serde_json::json!(["2.5",{"x":true}]),
            ),
        ] {
            let expression = std::ffi::CString::new(expression).unwrap();
            let value = py.eval(&expression, None, None).unwrap();
            assert_eq!(super::py_to_json_value_for(None, &value).unwrap(), expected);
        }
    });
}

#[test]
fn failed_inherited_float_protocol_keeps_its_cause_and_runs_once() {
    Python::initialize();
    Python::attach(|py| {
        let module = PyModule::from_code(py, pyo3::ffi::c_str!("events = []\nclass HidingMeta(type):\n def __getattribute__(cls, name):\n  if name in ('__float__', '__index__', '__mro__', '__dict__'):\n   events.append('metadata')\n   raise AttributeError(name)\n  return type.__getattribute__(cls, name)\nclass Base:\n def __float__(self):\n  events.append('float')\n  raise TypeError('controlled float failure')\nclass Number(Base, metaclass=HidingMeta):\n pass\nvalue = Number()\n"), pyo3::ffi::c_str!("numeric_test.py"), pyo3::ffi::c_str!("numeric_test")).unwrap();
        let value = module.getattr("value").unwrap();
        full_argument_document(
            super::py_to_json_value_for(None, &value).unwrap_err(),
            "value.float",
            "Number",
            "TypeError: controlled float failure",
        );
        assert_eq!(
            module
                .getattr("events")
                .unwrap()
                .extract::<Vec<String>>()
                .unwrap(),
            ["float"]
        );
    });
}
