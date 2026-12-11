import sc_compose


def test_unknown_first_block_key_warns_without_changing_body():
    parsed = sc_compose.parse_template_document(
        "---\nexamples: [{name: Ada}]\nmetadata: {examples: []}\n---\nHello\n"
    )
    diagnostics = parsed.frontmatter.diagnostics
    assert len(diagnostics) == 1
    assert diagnostics[0].code == "WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY"
    assert diagnostics[0].severity == "warning"
    assert "examples" in diagnostics[0].message
    assert "metadata" in diagnostics[0].message
    assert parsed.body == "Hello\n"


def test_known_keys_and_later_unknown_block_do_not_warn():
    body = "---\nexamples: []\n---\nHello\n"
    parsed = sc_compose.parse_template_document(
        "---\nmetadata: {examples: []}\n---\n" + body
    )
    assert parsed.frontmatter.diagnostics == []
    assert len(parsed.passes) == 1
    assert parsed.body == body
