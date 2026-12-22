"""Rendering boundary contracts from the release boundary campaigns.

Not covered here: help, examples, templates, append, verify, extract, init,
frontmatter-init and resolve commands. This probe covers the architect's fixed
18 render and nine Python boundaries, not all 95 historical hint checks.
"""
from __future__ import annotations

import json
import random

from harness import Case

# FR-7b and docs/error-code-registry.md; these are not learned from the target.
_ROWS = (
    ("yaml-syntax", 3, "ERR_CONFIG_PARSE", True),
    ("json-syntax", 3, "ERR_CONFIG_PARSE", True),
    ("frontmatter-syntax", 3, "ERR_CONFIG_PARSE", True),
    ("template-syntax", 2, "ERR_RENDER_TEMPLATE", True),
    ("var-file-missing", 3, "ERR_IO", False),
    ("template-missing", 3, "ERR_RESOLVE_NOT_FOUND", True),
    ("var-file-list", 3, "ERR_CONFIG_VARFILE", True),
    ("var-file-number", 3, "ERR_CONFIG_VARFILE", True),
    ("var-file-invalid-key", 3, "ERR_CONFIG_VARFILE", True),
    ("var-empty-name", 3, "ERR_ARGUMENT", False),
    ("var-invalid-name", 3, "ERR_ARGUMENT", False),
    ("include-escape", 2, "ERR_INCLUDE_ESCAPE", True),
    ("include-missing", 2, "ERR_INCLUDE_NOT_FOUND", True),
    ("include-cycle", 2, "ERR_INCLUDE_CYCLE", True),
    ("template-escape", 3, "ERR_RESOLVE_ESCAPE", True),
    ("required-missing", 2, "ERR_VAL_MISSING_REQUIRED", True),
    ("undeclared-strict", 2, "ERR_VAL_UNDECLARED_TOKEN", True),
    ("extra-variable", 2, "ERR_VAL_EXTRA_INPUT", True),
)


def _error(expected_exit, expected_code, python=False):
    def oracle(result):
        if result.exit != expected_exit:
            return "expected exit %s, observed %s" % (expected_exit, result.exit)
        try:
            document = json.loads(result.stdout)
            if python:
                code = document.get("code") if document.get("is_error") is True else None
            else:
                errors = [item for item in document["diagnostics"] if item.get("severity") == "error"]
                code = errors[0]["code"] if errors else None
        except (ValueError, KeyError, TypeError, IndexError):
            return "expected a JSON error document"
        if code != expected_code:
            return "expected %s, observed %s" % (expected_code, code)
        return None
    return oracle


def _cli(case_id, row, suffix="", variable="value", surrounding="valid text\n"):
    kind, exit_code, code, baseline = row
    template = "template%s.md.j2" % suffix
    var_file = "vars%s.yaml" % suffix
    files = {"root/" + template: surrounding}
    args = ["render", "--json", "--root", "@DIR/root", "--file", "@DIR/root/" + template]
    if kind.startswith("var-file") or kind in ("yaml-syntax", "json-syntax"):
        data = {
            "yaml-syntax": variable + ": [\n", "json-syntax": '{"' + variable + '":',
            "var-file-list": "- 1\n", "var-file-number": "3\n",
            "var-file-invalid-key": '"bad name%s": 1\n' % suffix,
        }
        if kind == "json-syntax":
            var_file = "vars%s.json" % suffix
        if kind in data:
            files["root/" + var_file] = data[kind]
        args += ["--var-file", "@DIR/root/" + var_file]
    elif kind == "frontmatter-syntax":
        files["root/" + template] = "---\nrequired_variables: [\n---\n" + surrounding
    elif kind == "template-syntax":
        files["root/" + template] = surrounding + "{% if %}"
    elif kind == "template-missing":
        files = {"root/keep": surrounding}
    elif kind in ("var-empty-name", "var-invalid-name"):
        args += ["--var", ("" if kind == "var-empty-name" else "bad name" + suffix) + "=1"]
    elif kind.startswith("include-"):
        included = {"include-escape": "../outside%s.md" % suffix,
                    "include-missing": "missing%s.md" % suffix,
                    "include-cycle": template}[kind]
        files["root/" + template] = surrounding + "@<" + included + ">\n"
        if kind == "include-escape":
            files["outside%s.md" % suffix] = "outside\n"
    elif kind == "template-escape":
        files["outside%s.md.j2" % suffix] = surrounding
        args[-1] = "@DIR/outside%s.md.j2" % suffix
    else:
        required = [] if kind == "undeclared-strict" else [variable]
        files["root/" + template] = (
            "---\nrequired_variables: " + json.dumps(required) + "\n---\n"
            + surrounding + "{{ " + variable + " }}\n"
        )
        if kind == "undeclared-strict":
            args += ["--strict"]
        elif kind == "extra-variable":
            args += ["--var", variable + "=ok", "--var", "extra%s=1" % suffix,
                     "--unknown-var-mode", "error"]
    return Case(case_id, files, args, baseline=baseline, oracle=_error(exit_code, code))


def _python(case_id, expression, code, files=None):
    source = (
        "import json\nfrom pathlib import Path\nimport sc_compose\n"
        "result = " + expression + "\n"
        "print(json.dumps({'is_error': isinstance(result, sc_compose.ScError), "
        "'code': getattr(result, 'code', None)}))\n"
    )
    return Case(case_id, files or {}, [], python=source, baseline=False,
                oracle=_error(0, code, python=True))


def cases(seed, count):
    result = [_cli("cli-" + row[0], row) for row in _ROWS]
    for name, text, code in (
        ("yaml-syntax", "value: [\n", "ERR_CONFIG_PARSE"),
        ("list", "- 1\n", "ERR_CONFIG_VARFILE"),
        ("invalid-key", '"a b": 1\n', "ERR_CONFIG_VARFILE"),
        ("missing", None, "ERR_IO"),
    ):
        result.append(_python("python-var-file-" + name,
                              "sc_compose.load_var_file('vars.yaml')", code,
                              {} if text is None else {"vars.yaml": text}))
    result.extend([
        _python("python-variable-name", "sc_compose.VariableName.create('a b')", "ERR_ARGUMENT"),
        _python("python-delimiters", "sc_compose.Renderer.with_delimiters('', '}}')", "ERR_ARGUMENT"),
        _python("python-template-syntax", "sc_compose.render_template('{% if %}', {})", "ERR_RENDER_TEMPLATE"),
        _python("python-include-escape", "sc_compose.expand_includes(Path('root/t.md').resolve(), Path('root').resolve())",
                "ERR_INCLUDE_ESCAPE", {"root/t.md": "@<../outside.md>\n", "outside.md": "outside\n"}),
        _python("python-include-cycle", "sc_compose.expand_includes(Path('root/t.md').resolve(), Path('root').resolve())",
                "ERR_INCLUDE_CYCLE", {"root/t.md": "@<t.md>\n"}),
    ])
    rng = random.Random(seed)
    for number in range(count):
        row = rng.choice(_ROWS)
        suffix = "_%08x" % rng.getrandbits(32)
        variable = "value_%08x" % rng.getrandbits(32)
        surrounding = rng.choice(["before\nafter\n", "unicode Ω\n", "text\ttext\n", "plain\n"])
        result.append(_cli("generated-%04d-%s" % (number, row[0]), row,
                           suffix, variable, surrounding))
    return result
