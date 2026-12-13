#[path = "support/mod.rs"]
mod support;

use support::{sc_compose, temp_root, write_file};

#[test]
fn project_allowed_root_permits_peer_and_escape_reports_sources() {
    let root = temp_root("config-peer");
    let project = root.join("project");
    let peer = root.join("peer");
    std::fs::create_dir_all(&project).unwrap();
    write_file(&peer.join("template.md.j2"), "peer body");
    let run = || {
        sc_compose()
            .args(["render", "--mode", "file", "--root"])
            .arg(&project)
            .args(["--file", "../peer/template.md.j2", "--json"])
            .output()
            .unwrap()
    };
    let refused = run();
    assert_eq!(refused.status.code(), Some(3), "{refused:?}");
    let json: serde_json::Value = serde_json::from_slice(&refused.stdout).unwrap();
    assert_eq!(json["diagnostics"][0]["code"], "ERR_RESOLVE_ESCAPE");
    write_file(
        &project.join(".sc/sc-compose.toml"),
        "[allowed_roots]\npeer = '../peer'\nmissing = '../missing'\n",
    );
    let allowed = run();
    assert!(allowed.status.success(), "{allowed:?}");
    let json: serde_json::Value = serde_json::from_slice(&allowed.stdout).unwrap();
    assert_eq!(json["payload"]["body"], "peer body");
    assert!(String::from_utf8_lossy(&allowed.stderr).contains("missing"));
    let blocked = sc_compose()
        .args(["render", "--mode", "file", "--root"])
        .arg(&project)
        .args(["--file", "../other/template.md.j2", "--json"])
        .output()
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&blocked.stdout).unwrap();
    assert_eq!(json["diagnostics"][0]["code"], "ERR_RESOLVE_ESCAPE");
    let message = json["diagnostics"][0]["message"].as_str().unwrap();
    assert!(
        message.contains("peer")
            && message.contains("missing")
            && message.contains("sc-compose.toml"),
        "{message}"
    );
}

#[test]
fn missing_configured_root_does_not_change_unrelated_render() {
    let root = temp_root("config-missing");
    let project = root.join("project");
    write_file(&project.join("template.md.j2"), "unrelated");
    let run = || {
        sc_compose()
            .args(["render", "--mode", "file", "--root"])
            .arg(&project)
            .args(["--file", "template.md.j2"])
            .output()
            .unwrap()
    };
    let before = run();
    write_file(
        &project.join(".sc/sc-compose.toml"),
        "[allowed_roots]\nmissing = '../gone'\n",
    );
    let after = run();
    assert_eq!(before.status.code(), after.status.code());
    assert_eq!(before.stdout, after.stdout);
    assert!(String::from_utf8_lossy(&after.stderr).contains("missing"));
}
