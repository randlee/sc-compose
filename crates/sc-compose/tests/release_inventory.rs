//! Release plans must publish workspace dependencies before the CLI.

#[test]
fn config_crate_precedes_cli_in_both_release_inventories() {
    let manifest: toml::Value =
        toml::from_str(include_str!("../../../release/publish-artifacts.toml"))
            .expect("release artifact manifest");
    let input: serde_json::Value =
        serde_json::from_str(include_str!("../../../release/sc-publish-install.json"))
            .expect("release installer input");
    let manifest_crates = manifest["crates"].as_array().expect("manifest crates");
    let input_crates = input["crates"].as_array().expect("input crates");
    let manifest_config = manifest_crates
        .iter()
        .find(|entry| entry["package"].as_str() == Some("sc-compose-config"))
        .expect("config crate in manifest");
    let manifest_cli = manifest_crates
        .iter()
        .find(|entry| entry["package"].as_str() == Some("sc-compose"))
        .expect("CLI crate in manifest");
    let input_config = input_crates
        .iter()
        .find(|entry| entry["package"] == "sc-compose-config")
        .expect("config crate in input");
    let input_cli = input_crates
        .iter()
        .find(|entry| entry["package"] == "sc-compose")
        .expect("CLI crate in input");
    assert_eq!(
        manifest_config["cargo_toml"].as_str(),
        Some("crates/sc-compose-config/Cargo.toml")
    );
    assert_eq!(manifest_config["publish"].as_bool(), Some(true));
    assert!(
        manifest_config["publish_order"].as_integer() < manifest_cli["publish_order"].as_integer()
    );
    assert_eq!(
        input_config["cargo_toml"],
        "crates/sc-compose-config/Cargo.toml"
    );
    assert_eq!(input_config["publish"], true);
    assert!(input_config["publish_order"].as_i64() < input_cli["publish_order"].as_i64());
}
