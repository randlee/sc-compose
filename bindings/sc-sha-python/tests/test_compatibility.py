import json
from pathlib import Path

import pytest

import sc_sha


CONFORMANCE_VECTORS = (
    Path(__file__).resolve().parents[1]
    / ".."
    / "sc-sha-go"
    / "testdata"
    / "conformance-v1.json"
)


def test_file_vector_and_result_shape() -> None:
    result = sc_sha.calculate_hash({"utf8_file_bytes": "hello\n".encode("utf-8")})
    assert result == {
        "kind": "template",
        "sha256": "5891b5b522d5df086d0ff0b110fbd9d21bb4fc7163af34d08286a2e846f6be03",
    }


def test_unicode_and_newline_policy_is_explicit() -> None:
    lf = sc_sha.calculate_hash({"utf8_file_bytes": "世界\n".encode("utf-8")})
    crlf = sc_sha.calculate_hash({"utf8_file_bytes": "世界\r\n".encode("utf-8")})
    assert lf == crlf

    with pytest.raises(sc_sha.ScShaError) as error:
        sc_sha.calculate_hash({"utf8_file_bytes": "世界"})
    assert error.value.code == "SC_SHA_INVALID_INPUT"


def test_composition_preserves_nodes_and_edges_shape() -> None:
    child = sc_sha.calculate_hash({"utf8_file_bytes": b"child\n"})["sha256"]
    root = sc_sha.calculate_hash({"utf8_file_bytes": b"root\n"})["sha256"]
    manifest = {
        "schema": "sc-sha/manifest/v1",
        "nodes": [
            {"source": {"kind": "local_path", "value": "root.md"}, "sha256": root},
            {"source": {"kind": "local_path", "value": "child.md"}, "sha256": child},
        ],
        "edges": [
            {
                "parent": {"kind": "local_path", "value": "root.md"},
                "child": {"kind": "local_path", "value": "child.md"},
                "occurrence": 0,
            }
        ],
    }
    result = sc_sha.calculate_composition_hash(manifest)
    assert result["kind"] == "composition"
    assert len(result["sha256"]) == 64
    assert result["sha256"] == result["sha256"].lower()


def test_recursive_composition_preserves_caller_order_and_repeated_edges() -> None:
    def digest(value: bytes) -> str:
        return sc_sha.calculate_hash({"utf8_file_bytes": value})["sha256"]

    root = {"kind": "local_path", "value": "root.md"}
    child = {"kind": "local_path", "value": "nested/child.md"}
    leaf = {"kind": "local_path", "value": "nested/leaf.md"}
    manifest = {
        "schema": "sc-sha/manifest/v1",
        "nodes": [
            {"source": root, "sha256": digest(b"root\n")},
            {"source": child, "sha256": digest(b"child\n")},
            {"source": leaf, "sha256": digest(b"leaf\n")},
        ],
        "edges": [
            {"parent": root, "child": child, "occurrence": 0},
            {"parent": child, "child": leaf, "occurrence": 0},
            {"parent": root, "child": child, "occurrence": 1},
        ],
    }

    result = sc_sha.calculate_composition_hash(manifest)
    assert result["kind"] == "composition"
    assert result["sha256"] == "b0188088d70b61539a37ea70e06313cc852d5fedb685c3abdb657c6b3365857e"


def test_composition_hash_changes_when_one_nested_child_changes() -> None:
    source = {"kind": "local_path", "value": "root.md"}
    child = {"kind": "local_path", "value": "child.md"}

    def compose(child_bytes: bytes) -> str:
        child_sha = sc_sha.calculate_hash({"utf8_file_bytes": child_bytes})["sha256"]
        return sc_sha.calculate_composition_hash(
            {
                "schema": "sc-sha/manifest/v1",
                "nodes": [
                    {"source": source, "sha256": sc_sha.calculate_hash({"utf8_file_bytes": b"root"})["sha256"]},
                    {"source": child, "sha256": child_sha},
                ],
                "edges": [{"parent": source, "child": child, "occurrence": 0}],
            }
        )["sha256"]

    assert compose(b"v1") != compose(b"v2")


def test_local_and_url_sources_are_tagged_distinctly() -> None:
    digest = sc_sha.calculate_hash({"utf8_file_bytes": b"same"})["sha256"]

    def compose(source: dict[str, str]) -> str:
        return sc_sha.calculate_composition_hash(
            {
                "schema": "sc-sha/manifest/v1",
                "nodes": [{"source": source, "sha256": digest}],
                "edges": [],
            }
        )["sha256"]

    assert compose({"kind": "local_path", "value": "same.md"}) != compose(
        {"kind": "url", "value": "https://example.test/same.md"}
    )


def test_malformed_manifest_and_invalid_utf8_have_stable_codes() -> None:
    with pytest.raises(sc_sha.ScShaError) as manifest_error:
        sc_sha.calculate_composition_hash({"schema": "v1", "nodes": [], "edges": [1]})
    assert manifest_error.value.code == "SC_SHA_INVALID_MANIFEST"

    with pytest.raises(sc_sha.ScShaError) as utf8_error:
        sc_sha.calculate_hash({"utf8_file_bytes": b"\xff"})
    assert utf8_error.value.code == "SC_SHA_INVALID_UTF8"

    with pytest.raises(sc_sha.ScShaError) as schema_error:
        sc_sha.calculate_composition_hash(
            {"schema": "sc-sha/manifest/v2", "nodes": [], "edges": []}
        )
    assert schema_error.value.code == "SC_SHA_UNSUPPORTED_MANIFEST_SCHEMA"

    with pytest.raises(sc_sha.ScShaError) as str_error:
        sc_sha.calculate_hash({"utf8_file_bytes": "hello"})
    assert str_error.value.code == "SC_SHA_INVALID_INPUT"


def test_malformed_manifest_digest_preserves_invalid_digest_code() -> None:
    with pytest.raises(sc_sha.ScShaError) as error:
        sc_sha.calculate_composition_hash(
            {
                "schema": "sc-sha/manifest/v1",
                "nodes": [
                    {
                        "source": {"kind": "local_path", "value": "root.md"},
                        "sha256": "not-hex",
                    }
                ],
                "edges": [],
            }
        )

    assert error.value.code == "SC_SHA_INVALID_DIGEST"


def test_parse_nodes_rejects_non_list_nodes_as_invalid_manifest() -> None:
    with pytest.raises(sc_sha.ScShaError) as error:
        sc_sha.calculate_composition_hash(
            {"schema": "sc-sha/manifest/v1", "nodes": {}, "edges": []}
        )

    assert error.value.code == "SC_SHA_INVALID_MANIFEST"


def test_parse_nodes_rejects_non_mapping_node_as_invalid_manifest() -> None:
    with pytest.raises(sc_sha.ScShaError) as error:
        sc_sha.calculate_composition_hash(
            {"schema": "sc-sha/manifest/v1", "nodes": [1], "edges": []}
        )

    assert error.value.code == "SC_SHA_INVALID_MANIFEST"


def test_parse_nodes_rejects_missing_source_as_invalid_manifest() -> None:
    with pytest.raises(sc_sha.ScShaError) as error:
        sc_sha.calculate_composition_hash(
            {
                "schema": "sc-sha/manifest/v1",
                "nodes": [{"sha256": "0" * 64}],
                "edges": [],
            }
        )

    assert error.value.code == "SC_SHA_INVALID_MANIFEST"


def test_sc_sha_error_str_is_human_readable_and_preserves_code() -> None:
    with pytest.raises(sc_sha.ScShaError) as error:
        sc_sha.calculate_hash({"utf8_file_bytes": "hello"})

    assert error.value.code == "SC_SHA_INVALID_INPUT"


def test_sc_sha_error_constructor_and_import_contract() -> None:
    import inspect

    error_type = sc_sha.ScShaError
    error = error_type("SC_SHA_PROBE", "probe message")

    assert error_type is sc_sha._native.ScShaError
    assert error_type.__module__ == "builtins"
    assert str(inspect.signature(error_type)) == "(code, message)"
    assert error.args == ("SC_SHA_PROBE", "probe message")
    assert str(error) == "probe message"
    assert error.code == "SC_SHA_PROBE"
    assert error.message == "probe message"
    assert issubclass(error_type, Exception)
    with pytest.raises(TypeError):
        error_type(code="SC_SHA_PROBE", message="probe message")


def test_shared_cross_language_conformance_vectors() -> None:
    vectors = json.loads(CONFORMANCE_VECTORS.read_text(encoding="utf-8"))

    for case in vectors["hash_cases"]:
        input_value = {"utf8_file_bytes": bytes.fromhex(case["utf8_file_bytes_hex"])}
        if "error_code" in case:
            with pytest.raises(sc_sha.ScShaError) as error:
                sc_sha.calculate_hash(input_value)
            assert error.value.code == case["error_code"], case["name"]
        else:
            assert sc_sha.calculate_hash(input_value)["sha256"] == case["sha256"], case["name"]

    for case in vectors["composition_cases"]:
        if "error_code" in case:
            with pytest.raises(sc_sha.ScShaError) as error:
                sc_sha.calculate_composition_hash(case["manifest"])
            assert error.value.code == case["error_code"], case["name"]
        else:
            assert (
                sc_sha.calculate_composition_hash(case["manifest"])["sha256"]
                == case["sha256"]
            ), case["name"]


def test_item_total_and_set_conformance_vectors() -> None:
    vectors = json.loads(CONFORMANCE_VECTORS.read_text(encoding="utf-8"))

    for case in vectors["item_cases"]:
        fields = [bytes.fromhex(value) for value in case["fields_hex"]]
        assert sc_sha.calculate_item_hash(fields) == {
            "kind": "item",
            "sha256": case["sha256"],
        }, case["name"]

    assert sc_sha.empty_set_total() == bytes(32)
    for case in vectors["total_cases"]:
        total = bytes.fromhex(case["start_hex"])
        for step in case["steps"]:
            operation = (
                sc_sha.add_to_set_total
                if step["op"] == "add"
                else sc_sha.remove_from_set_total
            )
            if "error_code" in case:
                with pytest.raises(sc_sha.ScShaError) as error:
                    operation(total, step["item_sha256"])
                assert error.value.code == case["error_code"], case["name"]
                break
            total = operation(total, step["item_sha256"])
        else:
            assert total.hex() == case["total_hex"], case["name"]

    for case in vectors["set_cases"]:
        header = [bytes.fromhex(value) for value in case["header_hex"]]
        total = bytes.fromhex(case["total_hex"])
        if "error_code" in case:
            with pytest.raises(sc_sha.ScShaError) as error:
                sc_sha.calculate_set_hash(header, total)
            assert error.value.code == case["error_code"], case["name"]
        else:
            assert sc_sha.calculate_set_hash(header, total) == {
                "kind": "set",
                "sha256": case["sha256"],
            }, case["name"]


def test_set_identity_rejects_wrong_types() -> None:
    cases = [
        lambda: sc_sha.calculate_item_hash([b"ok", "not bytes"]),
        lambda: sc_sha.add_to_set_total("00" * 32, "00" * 32),
        lambda: sc_sha.add_to_set_total(bytes(32), 7),
        lambda: sc_sha.calculate_set_hash([], "00" * 32),
        lambda: sc_sha.calculate_item_hash([bytearray(b"not bytes")]),
        lambda: sc_sha.calculate_item_hash([memoryview(b"not bytes")]),
    ]
    for call in cases:
        with pytest.raises(sc_sha.ScShaError) as error:
            call()
        assert error.value.code == "SC_SHA_INVALID_INPUT"
