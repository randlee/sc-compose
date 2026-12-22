# sc-compose Python bindings

`sc-compose` provides Python bindings for the standalone template-composition
engine from the `sc-compose` project.

The package targets Python 3.9+ (Windows ARM64 wheels start at Python 3.11) and exposes the composition APIs as a native
extension built with `maturin` and `pyo3`.

## Install

```bash
pip install sc-compose
```

For release rehearsals, pre-release artifacts are published to TestPyPI:

```bash
pip install -i https://test.pypi.org/simple/ sc-compose
```

## Example

```python
from sc_compose import render_template

result = render_template("Hello {{ name }}", {"name": "world"})
print(result)
```

## Argument errors

Fallible calls return `ScError` instead of raising. Test
`isinstance(result, sc_compose.ScError)` and branch on `result.code`. A wrong
argument type is `ERR_ARGUMENT`, with the offending parameter in
`result.details`. The constructors of `VariableName`, `ProfileName`,
`ConfiningRoot`, `ComposePolicy`, `PassConfig`, `ComposeRequest`,
`NamedTemplateAsset`, and `LoadedTemplateRequest` are `.create(...)`.
`result.to_json()` is the same document the CLI prints in `diagnostics[0]`.
Missing arguments, extra positional arguments, and unknown keywords remain
Python `TypeError`s. For optional typed parameters, explicit `None` selects the
documented default, just like omitting the argument. Interpreter-level
exceptions (`KeyboardInterrupt`, `SystemExit`, `MemoryError`) still propagate.

## Project

- Repository: <https://github.com/randlee/sc-compose>
- Documentation: see the repository `README.md` and `docs/`
