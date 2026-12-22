//! Configured confinement roots remain data and have one human rendering.
#[path = "support/mod.rs"]
mod support;

use support::{sc_compose, temp_root, write_file};

#[test]
fn escape_json_has_allowed_roots_details_and_one_human_block() {
    let directory = temp_root("labelled-escape");
    let workspace = directory.join("workspace");
    std::fs::create_dir_all(workspace.join("extra")).unwrap();
    write_file(&directory.join("denied.j2"), "secret");
    write_file(&workspace.join("entry.j2"), "@<../denied.j2>\n");
    write_file(
        &workspace.join(".sc/sc-compose.toml"),
        "[allowed_roots]\nextra = 'extra'\nmissing = 'missing'\ninvalid = 3\n",
    );
    let output = sc_compose()
        .current_dir(&workspace)
        .args(["render", "--file", "entry.j2", "--root", ".", "--json"])
        .run();
    assert!(!output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let error = &json["diagnostics"][0];
    assert_eq!(error["code"], "ERR_INCLUDE_ESCAPE");
    assert!(!error["message"].as_str().unwrap().contains("Allowed roots"));
    let roots = error["details"]["allowed_roots"].as_array().unwrap();
    assert_eq!(roots[0]["name"], "root");
    assert_eq!(roots[0]["source"], "enforced root");
    let extra = roots.iter().find(|root| root["name"] == "extra").unwrap();
    let extra_path = std::path::Path::new(extra["path"].as_str().unwrap());
    assert!(extra_path.is_absolute());
    assert_eq!(
        extra_path.canonicalize().unwrap(),
        workspace.join("extra").canonicalize().unwrap()
    );
    assert!(extra["source"].as_str().unwrap().starts_with("project:"));
    let skipped = error["details"]["skipped_roots"].as_array().unwrap();
    for name in ["missing", "invalid"] {
        let root = skipped.iter().find(|root| root["name"] == name).unwrap();
        assert!(root["reason"].as_str().unwrap().contains(name));
    }
    let output = sc_compose()
        .current_dir(&workspace)
        .args(["render", "--file", "entry.j2", "--root", "."])
        .run();
    assert!(!output.status.success());
    let human = String::from_utf8(output.stderr).unwrap();
    assert_eq!(human.matches("Allowed roots:").count(), 1, "{human}");
    let block = human.split_once("Allowed roots:\n").unwrap().1;
    assert!(
        block.lines().next().unwrap().ends_with("(enforced root)"),
        "{human}"
    );
    assert!(block.contains("extra: "), "{human}");
    for root in skipped {
        assert!(
            block.contains(&format!("{}, skipped", root["reason"].as_str().unwrap())),
            "{human}"
        );
    }
}

#[test]
fn report_smoke_escape_keeps_configured_skipped_roots() {
    let directory = temp_root("smoke-skipped-root");
    let workspace = directory.join("workspace");
    std::fs::create_dir_all(&workspace).unwrap();
    write_file(&directory.join("blocked.j2"), "secret");
    write_file(&workspace.join("fixture.j2"), "@<../blocked.j2>\n");
    write_file(&workspace.join("vars.json"), "{}");
    write_file(
        &workspace.join(".sc/sc-compose.toml"),
        "[allowed_roots]\nblocked = 'missing'\n",
    );
    let output = sc_compose()
        .current_dir(&workspace)
        .args([
            "reports",
            "smoke",
            "--fixture",
            "fixture.j2",
            "--vars",
            "vars.json",
            "--root",
            ".",
            "--json",
        ])
        .run();
    assert!(!output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let error = &json["diagnostics"][0];
    assert_eq!(error["code"], "ERR_INCLUDE_ESCAPE");
    let skipped = error["details"]["skipped_roots"].as_array().unwrap();
    let blocked = skipped
        .iter()
        .find(|root| root["name"] == "blocked")
        .unwrap();
    assert!(
        blocked["reason"]
            .as_str()
            .unwrap()
            .contains("does not exist")
    );
}
