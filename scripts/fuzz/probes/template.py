"""Template probes for syntax, delimiters, includes and multipass rendering."""
from __future__ import annotations

import json
import random
import string

from harness import Case

# Fixed template inputs from previous focused runs; these have no machine paths.
FIXED = [('loop-nested',
  {'t.md': "{% for a in [1,2] %}{% for b in 'xy' %}{{a}}{{b}}{{loop.index}} {% endfor %}{% endfor %}\n"},
  't.md',
  []),
 ('cond-else', {'t.md': '{% if x %}A{% elif y %}B{% else %}C{% endif %}\n'}, 't.md', ['--var', 'y=1']),
 ('macro',
  {'t.md': "{% macro m(a, b='d') %}[{{a}}|{{b}}]{% endmacro %}{{ m(1) }}{{ m('z', b=2) }}\n"},
  't.md',
  []),
 ('filters',
  {'t.md': "{{ 'aBc'|upper }} {{ [3,1,2]|sort|join(',') }} {{ name|default('dflt') }} {{ 'x'*3 }} {{ ' s '|trim "
           '}}\n'},
  't.md',
  []),
 ('ws-control', {'t.md': 'a\n  {%- if true -%}\n  b\n  {%- endif -%}\n  c\n'}, 't.md', []),
 ('unicode', {'t.md': 'héllo {{ n }} 日本 🎉 {{ n|length }}\n'}, 't.md', ['--var', 'n=ñ字🎉']),
 ('lenient-undef', {'t.md': '[{{ nope }}][{{ nope.attr }}]\n'}, 't.md', []),
 ('noFM-plain', {'t.md': 'Hello {{ who }}\n'}, 't.md', ['--var', 'who=W']),
 ('set-block', {'t.md': '{% set x %}in{% endset %}{{ x }}{% set y = [1,2] %}{{ y|length }}\n'}, 't.md', []),
 ('raw-block', {'t.md': '{% raw %}{{ keep }}{% endraw %}\n'}, 't.md', []),
 ('comment', {'t.md': 'a{# {{ c }} #}b\n'}, 't.md', []),
 ('multipass', {'t.md': '{{ a }} {{{ b }}}\n'}, 't.md', ['--var', 'a=A', '--var', 'b=B']),
 ('multipass-chain', {'t.md': '{{ a }}\n'}, 't.md', ['--var', 'a={{{ b }}}', '--var', 'b=B']),
 ('multipass-literal3', {'t.md': "{{{ b }}} {{ '{{{' }}\n"}, 't.md', ['--var', 'b=B']),
 ('multipass-all', {'t.md': '{{ a }} {{{ b }}}\n'}, 't.md', ['--all', '--var', 'a=A', '--var', 'b=B']),
 ('loop-vars',
  {'t.md': '{% for i in xs %}{{ i.n }}{% if not loop.last %},{% endif %}{% endfor %}\n',
   'v.json': '{"xs":[{"n":1},{"n":"two"},{"n":null}]}'},
  't.md',
  ['--var-file', 'v.json']),
 ('fm-defaults', {'t.md': '---\nrequired_variables: [a]\ndefaults:\n  a: D\n---\n{{ a }}\n'}, 't.md', []),
 ('inc-basic', {'t.md': 'top\n@inc/a.md\nend\n', 'inc/a.md': 'A {{ v }}\n'}, 't.md', ['--var', 'v=1']),
 ('inc-nested-rel', {'t.md': '@inc/a.md\n', 'inc/a.md': 'A\n@b.md\n', 'inc/b.md': 'B\n'}, 't.md', []),
 ('inc-dotdot', {'t.md': '@inc/a.md\n', 'inc/a.md': '@../c.md\n', 'c.md': 'C\n'}, 't.md', []),
 ('inc-cycle', {'t.md': '@a.md\n', 'a.md': '@b.md\n', 'b.md': '@a.md\n'}, 't.md', []),
 ('inc-self', {'t.md': '@t.md\n'}, 't.md', []),
 ('inc-missing', {'t.md': 'x\n@nope.md\n'}, 't.md', []),
 ('inc-escape', {'t.md': '@../../etc/hosts\n'}, 't.md', []),
 ('inc-inline-not', {'t.md': 'mail me@x.md please\n'}, 't.md', []),
 ('inc-fm', {'t.md': '@a.md\n', 'a.md': '---\nrequired_variables: []\n---\nA\n'}, 't.md', []),
 ('inc-unicode', {'t.md': '@ü.md\n', 'ü.md': 'U\n'}, 't.md', []),
 ('inc-dir', {'t.md': '@inc\n', 'inc/x.md': 'x'}, 't.md', []),
 ('e-syntax', {'t.md': 'a\n{% if x %}\nb\n'}, 't.md', []),
 ('e-syntax2', {'t.md': '{{ a b }}\n'}, 't.md', []),
 ('e-unk-filter', {'t.md': "{{ 'a'|nosuch }}\n"}, 't.md', []),
 ('e-strict-undef', {'t.md': '{{ x.y.z }}\n'}, 't.md', ['--strict']),
 ('e-strict-attr',
  {'t.md': '{{ x.missing }}\n', 'v.json': '{"x":{"a":1}}'},
  't.md',
  ['--strict', '--var-file', 'v.json']),
 ('e-raise', {'t.md': "{{ raise_exception('boom here') }}\n"}, 't.md', []),
 ('e-raise-loc', {'t.md': "line1\nline2 {{ raise_exception('at line two') }}\n"}, 't.md', []),
 ('e-raise-inc', {'t.md': '@a.md\n', 'a.md': "x\n{{ raise_exception('in include') }}\n"}, 't.md', []),
 ('e-type', {'t.md': "{{ 1 + 'a' }}\n"}, 't.md', []),
 ('e-type2', {'t.md': '{% for x in 5 %}{% endfor %}\n'}, 't.md', []),
 ('e-divzero', {'t.md': '{{ 1 // 0 }}\n'}, 't.md', []),
 ('e-call-undef', {'t.md': '{{ nofn() }}\n'}, 't.md', []),
 ('e-syntax-inc', {'t.md': '@a.md\n', 'a.md': 'ok\n{% endif %}\n'}, 't.md', []),
 ('e-unclosed-var', {'t.md': '{{ a\n'}, 't.md', []),
 ('e-bad-fm', {'t.md': '---\nrequired_variables: [\n---\nx\n'}, 't.md', []),
 ('e-required-missing', {'t.md': '---\nrequired_variables: [a]\n---\n{{ a }}\n'}, 't.md', []),
 ('e-macro-arity', {'t.md': '{% macro m(a) %}{% endmacro %}{{ m(1,2,3) }}\n'}, 't.md', []),
 ('json-auto', {'t.json': '{"value": "{{ value }}"}\n'}, 't.json', ['--var', 'value=a"b']),
 ('json-legacy-fm',
  {'t.json': '---\njson_escape_mode: legacy\n---\n{"value": "{{ value }}"}\n'},
  't.json',
  ['--var', 'value=a"b']),
 ('json-legacy-cli',
  {'t.json': '{"value": "{{ value }}"}\n'},
  't.json',
  ['--json-escape-mode', 'legacy', '--var', 'value=a"b']),
 ('json-legacy-cli-safe',
  {'t.json': '{"value": "{{ value }}"}\n'},
  't.json',
  ['--json-escape-mode', 'legacy', '--var', 'value=safe']),
 ('json-legacy-fm-safe',
  {'t.json': '---\njson_escape_mode: legacy\n---\n{"value": "{{ value }}"}\n'},
  't.json',
  ['--var', 'value=safe']),
 ('json-auto-tojson', {'t.json': '{"value": {{ value|tojson }}}\n'}, 't.json', ['--var', 'value=a"b']),
 ('json-auto-bad', {'t.json': '{"value": {{ value }}, }\n'}, 't.json', ['--var', 'value=1']),
 ('json-auto-num', {'t.json': '{"n": {{ n }}}\n'}, 't.json', ['--var', 'n=3']),
 ('fi-basic', {'t.md': '---\nrequired_variables: []\n---\ntop\n@inc/a.md\nend\n', 'inc/a.md': 'A\n'}, 't.md', []),
 ('fi-nested-rel',
  {'t.md': '---\nrequired_variables: []\n---\n@inc/a.md\n', 'inc/a.md': 'A\n@b.md\n', 'inc/b.md': 'B\n'},
  't.md',
  []),
 ('fi-dotdot',
  {'t.md': '---\nrequired_variables: []\n---\n@inc/a.md\n', 'inc/a.md': '@../c.md\n', 'c.md': 'C\n'},
  't.md',
  []),
 ('fi-cycle',
  {'t.md': '---\nrequired_variables: []\n---\n@a.md\n', 'a.md': '@b.md\n', 'b.md': '@a.md\n'},
  't.md',
  []),
 ('fi-self', {'t.md': '---\nrequired_variables: []\n---\n@t.md\n'}, 't.md', []),
 ('fi-missing', {'t.md': '---\nrequired_variables: []\n---\nx\n@nope.md\n'}, 't.md', []),
 ('fi-escape', {'t.md': '---\nrequired_variables: []\n---\n@../../../../../../etc/hosts\n'}, 't.md', []),
 ('fi-dir', {'t.md': '---\nrequired_variables: []\n---\n@inc\n', 'inc/x.md': 'x'}, 't.md', []),
 ('fi-var-in-inc',
  {'t.md': '---\nrequired_variables: [v]\n---\n@a.md\n', 'a.md': 'A {{ v }}\n'},
  't.md',
  ['--var', 'v=1']),
 ('fi-raise-inc',
  {'t.md': '---\nrequired_variables: []\n---\n@a.md\n', 'a.md': "x\n{{ raise_exception('in include') }}\n"},
  't.md',
  []),
 ('fi-syntax-inc', {'t.md': '---\nrequired_variables: []\n---\n@a.md\n', 'a.md': 'ok\n{% endif %}\n'}, 't.md', []),
 ('mp-fm',
  {'t.md': '---\nrequired_variables: [a]\n---\n{{ a }} {{{ b }}}\n'},
  't.md',
  ['--var', 'a=A', '--var', 'b=B']),
 ('mp-chain',
  {'t.md': '---\nrequired_variables: [a]\n---\n{{ a }}\n'},
  't.md',
  ['--var', 'a={{{ b }}}', '--var', 'b=B']),
 ('json-legacy-fm',
  {'t.json': '---\njson_escape_mode: legacy\n---\n{"value": "{{ value }}"}\n'},
  't.json',
  ['--var', 'value=safe']),
 ('json-legacy-cli',
  {'t.json': '{"value": "{{ value }}"}\n'},
  't.json',
  ['--json-escape-mode', 'legacy', '--var', 'value=safe']),
 ('json-auto', {'t.json': '{"value": "{{ value }}"}\n'}, 't.json', ['--var', 'value=safe']),
 ('json-auto-quote', {'t.json': '{"value": "{{ value }}"}\n'}, 't.json', ['--var', 'value=a"b']),
 ('fi-basic',
  {'t.md': '---\nrequired_variables: []\n---\ntop\n@<inc/a.md>\nend\n', 'inc/a.md': 'A\n'},
  't.md',
  []),
 ('fi-nested-rel',
  {'t.md': '---\nrequired_variables: []\n---\n@<inc/a.md>\n', 'inc/a.md': 'A\n@<b.md>\n', 'inc/b.md': 'B\n'},
  't.md',
  []),
 ('fi-dotdot',
  {'t.md': '---\nrequired_variables: []\n---\n@<inc/a.md>\n', 'inc/a.md': '@<../c.md>\n', 'c.md': 'C\n'},
  't.md',
  []),
 ('fi-cycle',
  {'t.md': '---\nrequired_variables: []\n---\n@<a.md>\n', 'a.md': '@<b.md>\n', 'b.md': '@<a.md>\n'},
  't.md',
  []),
 ('fi-self', {'t.md': '---\nrequired_variables: []\n---\n@<t.md>\n'}, 't.md', []),
 ('fi-missing', {'t.md': '---\nrequired_variables: []\n---\nx\n@<nope.md>\n'}, 't.md', []),
 ('fi-escape', {'t.md': '---\nrequired_variables: []\n---\n@<../../../../../../etc/hosts>\n'}, 't.md', []),
 ('fi-dir', {'t.md': '---\nrequired_variables: []\n---\n@<inc>\n', 'inc/x.md': 'x'}, 't.md', []),
 ('fi-var-in-inc',
  {'t.md': '---\nrequired_variables: [v]\n---\n@<a.md>\n', 'a.md': 'A {{ v }}\n'},
  't.md',
  ['--var', 'v=1']),
 ('fi-raise-inc',
  {'t.md': '---\nrequired_variables: []\n---\n@<a.md>\n', 'a.md': "x\n{{ raise_exception('in include') }}\n"},
  't.md',
  []),
 ('fi-syntax-inc',
  {'t.md': '---\nrequired_variables: []\n---\n@<a.md>\n', 'a.md': 'ok\n{% endif %}\n'},
  't.md',
  []),
 ('fi-nofm', {'t.md': '@<a.md>\n', 'a.md': 'A\n'}, 't.md', []),
 ('fi-strict-inc',
  {'t.md': '---\nrequired_variables: []\n---\n@<a.md>\n', 'a.md': 'l1\n{{ q.r }}\n'},
  't.md',
  ['--strict']),
 ('fi-unkfilter-inc',
  {'t.md': '---\nrequired_variables: []\n---\n@<d/a.md>\n', 'd/a.md': 'l1\nl2 {{ 1|zz }}\n'},
  't.md',
  []),
 ('fi-type-inc', {'t.md': '---\nrequired_variables: []\n---\n@<a.md>\n', 'a.md': "{{ 1 + 'a' }}\n"}, 't.md', []),
 ('fi-deep',
  {'t.md': '---\nrequired_variables: []\n---\n@<a.md>\n',
   'a.md': '@<b.md>\n',
   'b.md': '@<c.md>\n',
   'c.md': "{{ raise_exception('deep') }}\n"},
  't.md',
  []),
 ('fi-raw',
  {'t.md': '---\nrequired_variables: []\n---\n{% raw %}\n@<a.md>\n{% endraw %}\n', 'a.md': '{{ x }}\n'},
  't.md',
  []),
 ('fi-uni', {'t.md': '---\nrequired_variables: []\n---\né\n@<ü/日.md>\n', 'ü/日.md': '🎉\n'}, 't.md', []),
 ('mp-fm',
  {'t.md': '---\nrequired_variables: [a]\n---\n{{ a }} {{{ b }}}\n'},
  't.md',
  ['--var', 'a=A', '--var', 'b=B']),
 ('mp-chain',
  {'t.md': '---\nrequired_variables: [a]\n---\n{{ a }}\n'},
  't.md',
  ['--var', 'a={{{ b }}}', '--var', 'b=B']),
 ('json-legacy-fm',
  {'t.json': '---\njson_escape_mode: legacy\n---\n{"value": "{{ value }}"}\n'},
  't.json',
  ['--var', 'value=safe']),
 ('json-legacy-cli',
  {'t.json': '{"value": "{{ value }}"}\n'},
  't.json',
  ['--json-escape-mode', 'legacy', '--var', 'value=safe']),
 ('json-auto', {'t.json': '{"value": "{{ value }}"}\n'}, 't.json', ['--var', 'value=safe']),
 ('json-auto-quote', {'t.json': '{"value": "{{ value }}"}\n'}, 't.json', ['--var', 'value=a"b'])]

DELIMITERS = [("<<", ">>"), ("${", "}"), ("|", "|"), ("<-", "->"), ("((", "))"),
              ("@@", "@@"), ("<%=", "%>"), ("[", "]"), ("{", "}"), ("$", "$"),
              ("a{", "}a"), ("x", "y"), ("ab", "ba"), ("[[", "]]-"), ("-[", "]"),
              ("[a", "b]"), ("__", "__"), ("«", "»"), ("⟦", "⟧")]


def _args(args):
    result = list(args)
    for i, item in enumerate(result[:-1]):
        if item == "--var-file":
            result[i + 1] = "@DIR/" + result[i + 1]
    return result


def _oracle(expected):
    def check(result):
        if result.exit != 0:
            return "generated nested template must render successfully"
        if result.stdout != (expected + "\n").encode("utf-8"):
            return "rendered nested template differs from the computed text"
        return None
    return check


def cases(seed, count):
    """Return fixed template inputs and `count` seeded nested templates."""
    output = []
    seen = set()

    def add(files, entry="t.md", extra=()):
        args = ["render", "--root", "@DIR", "--file", entry, *_args(extra)]
        key = (tuple(sorted(files.items())), tuple(args))
        if key in seen:
            return
        seen.add(key)
        output.append(Case(f"template-fixed-{len(seen)}", files, args))

    for _name, files, entry, extra in FIXED:
        add(files, entry, extra)

    delimiter_inputs = [
        ("abcdefghijklm", "nopqrstuvwxy", "A abcdefghijklm x nopqrstuvwxy B", "x=1"),
        ("bcdefghijklm", "nopqrstuvwxyz", "A bcdefghijklm x nopqrstuvwxyz B", "x=1"),
        ("abcdefghijklm", "nopqrstuvwxyz", "A abcdefghijklm x nopqrstuvwxyz B", "x=1"),
        ("abcdefghijklm", "nopqrstuvwxyz", "A abcdefghijklm X nopqrstuvwxyz B", "X=9"),
        ("abcdefghijklmnopqrstuvwxyz", "]", "A abcdefghijklmnopqrstuvwxyz X ] B", "X=9"),
        ("[", "abcdefghijklmnopqrstuvwxyz", "A [ X abcdefghijklmnopqrstuvwxyz B", "X=9"),
    ]
    for ch in string.ascii_lowercase:
        delimiter_inputs.extend([("[[", ch, "A [[ X " + ch + " B", "X=9"),
                                 (ch, ch, "A " + ch + " X " + ch + " B", "X=9")])
    for opening, closing in DELIMITERS:
        delimiter_inputs.append((opening, closing,
                                 f"A {opening} x {closing} B {opening}x{closing} C {opening}- x -{closing} D", "x=1"))
    for opening, closing, template, variable in delimiter_inputs:
        add({"t.md": template}, extra=["--variable-delimiters", opening, closing, "--var", variable])
    nested = "{% for r in rows %}{% for v in r %}{% if v %}[[ v ]]{% else %}-{% endif %}{# c #}{% endfor %};\n{%- endfor %}\n"
    add({"t.md": nested, "rows.json": json.dumps({"rows": [[1, 0, "q"], [], ["é"]]})},
        extra=["--var-file", "rows.json", "--variable-delimiters", "[[", "]]"])
    add({"t.md": "{% for i in [1,2] -%}\n  <<i>>é\n{%- endfor %}\n<< x|upper >>"},
        extra=["--variable-delimiters", "<<", ">>", "--var", "x=1"])
    for option in (["--all"], ["--brace-count", "2"], ["--brace-count", "3"]):
        add({"t.md": "A [[ x ]] {{ x }} {{{ x }}} {{{{ x }}}}"},
            extra=[*option, "--variable-delimiters", "[[", "]]", "--var", "x=1"])
    add({"t.md": "{% for a in [1,2] %}\n  {%- for b in ['ü','日'] -%}\n {{a}}{{ b }}\n  {%- endfor %}\n{% endfor %}\n{{ y }}|{{ x }}\n"},
        extra=["--var", "x=1"])
    add({"t.md": "{%- if x -%}  ✓ {{x}}  {%- endif -%}\n\n  {# z #}\n{{ missing.field }}end\n"},
        extra=["--var", "x=1"])

    rng = random.Random(seed)
    for index in range(count):
        token = rng.choice(["hello", "é字", "value", "λ", "end"]) + str(rng.randrange(10000))
        template, expected = token, token
        for depth in range(rng.randrange(1, 6)):
            if rng.choice([True, False]):
                repeats = rng.randrange(1, 4)
                template = "{% for item" + str(depth) + " in " + str(list(range(repeats))) + " %}" + template + "{% endfor %}"
                expected *= repeats
            else:
                condition = rng.choice([True, False])
                template = "{% if " + ("true" if condition else "false") + " %}" + template + "{% else %}fallback{% endif %}"
                if not condition:
                    expected = "fallback"
        output.append(Case(f"template-generated-{index}", {"t.md": template},
                           ["render", "--root", "@DIR", "--file", "t.md"], oracle=_oracle(expected)))
    return output
