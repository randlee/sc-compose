"""Shape probes for JSON and YAML variable files and wheel loading."""
from __future__ import annotations

import json
import random

from harness import Case

# Variable-file input corpus, represented as bytes so BOM and CRLF are retained.
LEGACY = [('dup_top_y', b'v: 1\nv: 2\n'),
 ('dup_nest_y', b'v: 1\nb:\n  c: 1\n  c: 2\n'),
 ('dup_list_flow_y', b'v: [{a: 1, a: 2}]\n'),
 ('dup_list_block_y', b'v:\n  - a: 1\n    a: 2\n'),
 ('dup_top_j', b'{"v":1,"v":2}'),
 ('dup_nest_j', b'{"v":1,"b":{"c":1,\n "c":2}}'),
 ('dup_list_j', b'{"v":[{"a":1,"a":2}]}'),
 ('dup_dot_j', b'{"v":1,"b":{"x.y":1,"x.y":2}}'),
 ('dup_br_y', b'v: 1\nb:\n  "a[0]": 1\n  "a[0]": 2\n'),
 ('dup_empty_j', b'{"v":1,"b":{"":1,"":2}}'),
 ('dup_uni_y', b'v: 1\nb:\n  \xc3\xa9: 1\n  \xc3\xa9: 2\n'),
 ('dup_alias_y', b'v: 1\nx: &A {a: 1}\nb:\n  <<: *A\n  q: 1\n  q: 2\n'),
 ('col_e_y', b'v: 1\nb: {\xc3\xa9: 1, \xc3\xa9: 2}\n'),
 ('col_han_j', b'{"v":"\xe6\xbc\xa2\xe6\xbc\xa2","v":2}'),
 ('col_emoji_j', b'{"v":"\xf0\x9f\x98\x80","v":2}'),
 ('col_tab_j', b'{"v":1,\t"v":2}'),
 ('col_tab_flow_y', b'v: {a: 1,\ta: 2}\n'),
 ('crlf_j', b'{"v":1,\r\n"b":{"c":1,\r\n"c":2}}'),
 ('lf_j', b'{"v":1,\n"b":{"c":1,\n"c":2}}'),
 ('crlf_y', b'v: 1\r\nb:\r\n  c: 1\r\n  c: 2\r\n'),
 ('bom_j', b'\xef\xbb\xbf{"v":1,"v":2}'),
 ('nobom_j', b'{"v":1,"v":2}'),
 ('bom_y', b'\xef\xbb\xbf{v: 1, v: 2}\n'),
 ('big_top_j', b'{"v":18446744073709551616}'),
 ('big_nest_j', b'{"v":1,"b":{"c":18446744073709551616}}'),
 ('big_arr_j', b'{"v":1,"b":[1,\n 18446744073709551616]}'),
 ('bigneg_j', b'{"v":-9223372036854775809}'),
 ('big_y', b'v: 1\nb:\n  c: 18446744073709551616\n'),
 ('big_arr_y', b'v: 1\nb: [1,\n 18446744073709551616]\n'),
 ('big_after_e_j', b'{"\xc3\xa9":1,"v":18446744073709551616}'),
 ('u64max_j', b'{"v":18446744073709551615}'),
 ('i64min_j', b'{"v":-9223372036854775808}'),
 ('float_j', b'{"v":1.5e10}'),
 ('f400_j', b'{"v":1e400}'),
 ('uni_j', b'{"v":"\xc3\xa9\xe6\xbc\xa2\xf0\x9f\x98\x80"}'),
 ('unikey_j', b'{"v":1,"\xc3\xa9":2}'),
 ('crlf_ok_j', b'{"v":\r\n"x"}'),
 ('bom_ok_j', b'\xef\xbb\xbf{"v":"x"}'),
 ('bom_ok_y', b'\xef\xbb\xbfv: x\n'),
 ('crlf_ok_y', b'v: x\r\nw: 2\r\n'),
 ('null_j', b'{"v":null}'),
 ('bool_y', b'v: true\n'),
 ('list_j', b'{"v":[1,2,[3]]}'),
 ('obj_y', b'v: {a: 1}\n'),
 ('neg0_j', b'{"v":-0}'),
 ('fexp_j', b'{"v":1E5}'),
 ('u64max_y', b'v: 18446744073709551615\n'),
 ('i64min_y', b'v: -9223372036854775808\n'),
 ('tabws_j', b'{"v":\t1}'),
 ('anchor_y', b'x: &A 5\nv: *A\n'),
 ('empty_str_j', b'{"v":""}'),
 ('big_float_y', b'v: 1.0e+400\n'),
 ('esc_j', b'{"v":"\\u00e9\\ud83d\\ude00"}'),
 ('deep_j', b'{"v":[[[[{"a":[1]}]]]]}')]

NUMBERS = ["9223372036854775807", "9223372036854775808", "18446744073709551615",
           "18446744073709551616", "-9223372036854775808", "-9223372036854775809",
           "1e308", "1e309", "-0.0", "0.1", "1.0", "3", "1E2",
           "123456789012345678901234567890"]
YAML_SCALARS = ["0x1F", "0o17", "017", "0b11", ".inf", "-.inf", ".nan", "1_000", "+12",
                "1.", "9223372036854775808", "18446744073709551616", "-9223372036854775809",
                "~", "null", "Null", "yes", "on", "True", "2001-12-14", '"0x1F"']
SHAPES = ['[]', '{}', '""', 'null', '[[]]', '[[],[[]],{}]',
          '[1,"a",true,null,1.5,[2],{"k":3}]', '{"":1}', '{"a b":1}', '[null]',
          json.dumps({"x": [[1, [2, [3, [4]]]]]} )]
EXTRA = [
    ("{{ a }}", '{"a":1,"a":2}', "json"),
    ("{{ a }}", 'a: 1\na: 2\n', "yaml"),
    ("{{ a.b }}", 'a:\n  b: 1\n  b: 2\n', "yaml"),
    ("{{ a }}", '{"a":"\\u0000x\\ud83d\\ude00"}', "json"),
    ("{{ a }}", '{"a":"\\ud800"}', "json"),
    ("{{ a }}", 'a: !!binary aGk=\n', "yaml"),
    ("{{ a }}", 'a: &x [1,2]\nb: *x\n', "yaml"),
    ("{{ a }}", '? [1,2]\n: 3\na: 1\n', "yaml"),
    ("{{ a }}", '1: x\na: 1\n', "yaml"),
    ("{{ a }}", 'a: {1: x, true: y, null: z}\n', "yaml"),
    ("{{ a }}", '[1,2]', "json"),
    ("{{ a }}", '', "json"),
    ("{{ a }}", '---\na: 1\n---\na: 2\n', "yaml"),
    ("{{ a }}", 'a: [\n', "yaml"),
    ("{{ a }}", '{"a":1', "json"),
    ("{{ a }}", '{"a":NaN}', "json"),
    ("{{ a }}", '{"a-b":1}', "json"),
    ("{{ a }}", '{"1a":1}', "json"),
    ("{{ missing }}|{{ a }}", '{"a":[]}', "json"),
    ("{{ a[5] }}|{{ a.x }}", '{"a":[1]}', "json"),
    ("{{ a.x.y }}", '{"a":{}}', "json"),
    ("{{ a }}", 'a: |\n  line1\n  line2\n', "yaml"),
    ("{{ a }}", 'a: 1.0e+3\n', "yaml"),
    ("{{ a }}", 'a: 1e3\n', "yaml"),
    ("{{ a }}", 'a: 0.1\nb: !!float 1\n', "yaml"),
    ("{{ a }}", 'a: !!str 12\n', "yaml"),
    ("{{ a }}", 'a: !custom 12\n', "yaml"),
]

WHEEL = r'''import json, sys
import sc_compose as sc

def done(value):
    if isinstance(value, sc.ScError):
        print(json.dumps({"ok": False, "code": value.code}))
        sys.exit(0)
    return value

context = done(sc.load_var_file(sys.argv[2]))
template = open(sys.argv[1], encoding="utf-8").read()
result = done(sc.render_template(template, context if isinstance(context, dict) else dict(context)))
print(json.dumps({"ok": True, "result": str(result)}))
'''


def _wheel_oracle(result):
    if result.exit != 0:
        return "Python raised instead of returning a value or ScError"
    document = json.loads(result.stdout)
    if document["ok"] or str(document.get("code") or "").startswith("ERR_"):
        return None
    return "refusal without an error code"


def _envelope_oracle(result):
    try:
        document = json.loads(result.stdout)
    except ValueError:
        return "stdout is not one JSON document"
    if document.get("schema_version") != "1":
        return "schema_version is not 1"
    body = document.get("payload", {}).get("body")
    errors = [item for item in document.get("diagnostics", []) if item.get("severity") == "error"]
    if result.exit == 0:
        return None if isinstance(body, str) and not errors else "success without a body, or with an error diagnostic"
    if result.exit not in (2, 3):
        return "unexpected exit %s" % result.exit
    return None if errors and errors[0].get("code") and body is None else "refusal without an error code, or with a body"


def _json_oracle(expected):
    def check(result):
        if result.exit != 0:
            return "generated valid value must render successfully"
        try:
            value = json.loads(result.stdout)
        except (ValueError, UnicodeDecodeError):
            return "generated value must render as JSON"
        if json.dumps(value, sort_keys=True, ensure_ascii=False) != json.dumps(expected, sort_keys=True, ensure_ascii=False):
            return "rendered JSON differs from the generated input value"
        return None
    return check


def _value(rng, depth):
    if depth and rng.randrange(3) == 0:
        return [_value(rng, depth - 1) for _ in range(rng.randrange(4))]
    if depth and rng.randrange(3) == 0:
        return {f"k{i}": _value(rng, depth - 1) for i in range(rng.randrange(4))}
    return rng.choice([None, True, False, rng.randint(-10000, 10000), "é字", "", 'a"b\\c\n'])


def _yaml(value):
    if isinstance(value, dict):
        return "{" + ", ".join(f"{key}: {_yaml(item)}" for key, item in value.items()) + "}"
    if isinstance(value, list):
        return "[" + ", ".join(_yaml(item) for item in value) + "]"
    return json.dumps(value, ensure_ascii=False)


def cases(seed, count):
    """Return all fixed shape cases followed by `count` seeded cases."""
    fixed = []
    for number in NUMBERS:
        fixed.append(("v={{ a }}|{{ a + 1 }}", '{"a":%s}' % number, "json"))
    for value in YAML_SCALARS:
        fixed.append(("v={{ a }}", "a: %s\n" % value, "yaml"))
    for value in SHAPES:
        for template in ("{{ a }}", "{% for i in a %}[{{ i }}]{% endfor %}", "{{ a|length }}|{{ a|tojson }}"):
            fixed.append((template, '{"a":%s}' % value, "json"))
    deep = "1"
    for _ in range(60):
        deep = "[%s]" % deep
    fixed.append(("{{ a }}", '{"a":%s}' % deep, "json"))
    deep = "1"
    for _ in range(60):
        deep = '{"k":%s}' % deep
    fixed.append(("{{ a.k.k.k }}", '{"a":%s}' % deep, "json"))
    fixed.extend(EXTRA)
    output = []
    seen = set()
    for template, content, ext in fixed:
        key = (template, content, ext)
        if key in seen:
            continue
        seen.add(key)
        n = len(seen)
        filename = f"input.{ext}"
        files = {"template.md": template, filename: content}
        args = ["render", "--root", "@DIR", "--file", "template.md", "--var-file", f"@DIR/{filename}"]
        output.append(Case(f"shape-fixed-{n}", files, args))
        output.append(Case(f"shape-fixed-json-{n}", files, ["render", "--json", *args[1:]],
                           baseline=False, oracle=_envelope_oracle))
        output.append(Case(f"shape-wheel-{n}", files, ["@DIR/template.md", f"@DIR/{filename}"],
                           python=WHEEL, baseline=False, oracle=_wheel_oracle))
    for name, content in LEGACY:
        ext = "json" if name.endswith("_j") else "yaml"
        filename = f"input.{ext}"
        files = {"template.md": "{{ v }}\n", filename: content}
        args = ["render", "--root", "@DIR", "--file", "template.md", "--var-file", f"@DIR/{filename}"]
        output.append(Case(f"shape-legacy-{name}", files, args))
        output.append(Case(f"shape-legacy-json-{name}", files, ["render", "--json", *args[1:]],
                           baseline=False, oracle=_envelope_oracle))
    rng = random.Random(seed)
    for index in range(count):
        if index % 2 == 0:
            value = _value(rng, 4)
        ext = "json" if index % 2 == 0 else "yaml"
        filename = f"input.{ext}"
        data = json.dumps({"a": value}, ensure_ascii=False) if ext == "json" else f"a: {_yaml(value)}\n"
        output.append(Case(f"shape-generated-{index}", {"template.md": "{{ a|tojson }}", filename: data},
                           ["render", "--root", "@DIR", "--file", "template.md", "--var-file", f"@DIR/{filename}"],
                           oracle=_json_oracle(value)))
    return output
