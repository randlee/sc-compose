"""Seeded rendering comparisons ported from the release differential campaigns."""
from __future__ import annotations

import json
import random

from harness import Case

# Hand-written outputs keep the unused-variable relation standalone and replayable.
# Literal suffixes on block pieces preserve the final newline under trim_blocks.
_GENERATED = (
    ("Hi {{ name }}!", "Hi Ada!"),
    ("{% for i in [1,2] %}{{ i }}{% endfor %}!", "12!"),
    ("{{ name | upper }}", "ADA"),
    ("{% if name %}yes{% endif %}!", "yes!"),
    ("{{ missing | default('fallback') }}", "fallback"),
    ("{{ 3 * 2 }}", "6"),
    ("{% raw %}{{ literal }}{% endraw %}!", "{{ literal }}!"),
)

_VALUES = {
    "name": "Zoë", "items": ["a", "b", "c"],
    "user": {"first": "A", "tags": ["x", "y"]}, "n": 3, "flag": True,
    "empty": [], "html": "<b>&\"'</b>", "nested": [[1, 2], [], [3]],
    "obj": {"k1": 1, "k2": None},
}
_PIECES = (
    "Hi {{ name }}\n",
    "{% for i in items %}{{ i }},{% endfor %}\n",
    "{% for i in items -%}\n  {{ i }}\n{%- endfor %}\nend\n",
    "{{ items|join('-') }}|{{ items|length }}|{{ name|upper }}|{{ name|lower }}\n",
    "{% if flag %}yes{% else %}no{% endif %}\n",
    "{{ missing }}|{{ user.missing }}|{{ user.first }}\n",
    "{% if missing %}A{% else %}B{% endif %}{{ missing|default('dflt') }}\n",
    "{% for r in nested %}[{% for c in r %}{{c}}{% else %}E{% endfor %}]{% endfor %}\n",
    "{{ html }}\n",
    "{{ obj }}|{{ obj.k2 }}|{{ empty }}|{{ n * 2 }}|{{ n / 2 }}\n",
    "line1\r\n{{ name }}\r\n{% if flag %}\r\nx\r\n{% endif %}\r\n",
    "日本語 {{ name }} 🎉\u200b{{ items[0] }}\n",
    "  {%- if flag %}  t  {% endif -%}  \n\n",
    "{% set x = 5 %}{{ x + n }}{% raw %}{{ notvar }}{% endraw %}\n",
    "{% for k, v in obj|items %}{{k}}={{v}};{% endfor %}\n",
    "{{ loop }}{% for i in items %}{{ loop.index }}{{ loop.first }}{{ loop.last }}{% endfor %}\n",
    "{{ user.tags[5] }}|{{ items[10] }}|{{ missing.deep.chain }}\n",
    "@<inc/a.md>\n{{ name }}\n",
    "pre\n@<inc/b.md>\npost\n",
    "{{ \"%s-%s\"|format(name, n) }} {{ items|reverse|list }} {{ items|first }} {{ range(3)|list }}\n",
    "no vars at all\n\n\n", "",
    "{{ name ~ '!' }}{{ name|trim|title }}{{ items|sort|join }}\n",
    "{% macro m(a) %}<{{a}}>{% endmacro %}{{ m(name) }}{{ m(missing) }}\n",
    "{{ user | tojson }}\n", "tabs\t{{ name }}\t\n\x0b\n",
    "{{ n is even }}{{ n is odd }}{{ missing is defined }}{{ name is string }}\n",
    "{{ 'a' if flag else 'b' }}{{ [1,2,3]|sum }}{{ items|select('ne','b')|list }}\n",
    "{# comment #}{{ name }}{#- c -#}\n",
    "{%- for i in empty %}x{% else %}none{% endfor %}\n",
)
_BRACES = (
    "{{{ name }}} {{ name }}\n", "{{{{ name }}}} {{{ n }}}\n",
    "<< name >> {{ name }} <<missing>> << user.first >>\n",
    "{{{ items|join('-') }}}{% if flag %}T{% endif %}\n",
    "{{{ html }}}|{{{{ user.tags[0] }}}}|{{{ missing }}}\n",
)
_LEGACY = (
    '{"a": "{{ name }}", "b": {{ n }}, "c": "{{ html }}"}\n',
    '{"x": "{{ missing }}", "l": "{{ items|join(\'\\n\') }}"}\n',
    '{"t": "{{ user.first }}\\t{{ name }}"}\n',
)


def _render(case_id, template, values, extra=(), filename="t.md.j2"):
    files = {
        filename: template, "vars.json": json.dumps(values, ensure_ascii=False),
        "inc/a.md": "A-{{ name }}\n", "inc/b.md": "B line\n@<inc/a.md>\n",
    }
    args = ["render", "--root", "@DIR", "--file", filename]
    if "--all" in extra:
        for number in (1, 2, 3):
            scoped = dict(values, name="P%d" % number, items=["q"], i="z", html="<h>")
            files["pass%d.json" % number] = json.dumps(scoped, ensure_ascii=False)
    else:
        args += ["--var-file", "vars.json"]
    return Case(case_id, files, args + list(extra), baseline=True)


def cases(seed, count):
    """Return all fixed cases followed by count seeded template combinations."""
    result = [_render("no-frontmatter-%02d" % number, text, _VALUES)
              for number, text in enumerate(_PIECES)]
    stack = "---\npass: 1\n---\n---\npass: 2\n---\n"
    third = stack + "---\npass: 3\n---\n"
    multiple = (
        (stack, "{{{ name }}} {{ items|join }}\n", 2),
        (third, "{{{{ name }}}} {{{ n }}} {{ name }}\n", 3),
        (stack, "{{{ missing }}}|{{{ user.first }}}|{{ missing }}\n", 2),
        (stack, "{% for i in items %}{{{ i }}}{{ i }}{% endfor %}\n", 2),
        (stack, "A {{{ name }}}\nB {{ html }}\r\n", 2),
    )
    for number, (header, body, passes) in enumerate(multiple):
        args = ["--all"]
        for current in range(1, passes + 1):
            args += ["--pass", str(current), "--var-file", "pass%d.json" % current]
        result.append(_render("multi-pass-%02d" % number, header + body, _VALUES, args))
    for number, text in enumerate(_BRACES):
        for braces in (2, 3, 4):
            result.append(_render("braces-%d-%d" % (number, braces), text, _VALUES,
                                  ["--brace-count", str(braces)]))
        result.append(_render("delimiters-%d" % number, text, _VALUES,
                              ["--variable-delimiters", "<<", ">>"]))
    for number, text in enumerate(_LEGACY):
        result.append(_render("legacy-json-%d" % number,
                              "---\njson_escape_mode: legacy\n---\n" + text,
                              _VALUES, filename="t.json.j2"))
    rng = random.Random(seed)
    for number in range(count):
        chosen = [rng.choice(_GENERATED) for _ in range(rng.randint(1, 4))]
        text = " ~ ".join(piece for piece, _ in chosen) + "\n"
        expected = (" ~ ".join(output for _, output in chosen) + "\n").encode("utf-8")
        values = {"name": "Ada"}
        if number % 2:
            values["unused_%08x" % rng.getrandbits(32)] = "{{ name }}"
        case = _render("generated-%04d" % number, text, values)
        case.oracle = _known_output(expected)
        result.append(case)
    return result


def _known_output(expected):
    def oracle(result):
        if result.exit != 0:
            return "expected successful rendering, observed exit %s" % result.exit
        if result.stdout != expected:
            return "rendered bytes differ from the hand-written output with or without unused input"
        return None
    return oracle
