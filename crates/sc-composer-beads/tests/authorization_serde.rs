use sc_composer_beads::PourAuthorization;
use serde_json::json;

#[test]
fn authorization_serde_keeps_wire_and_borrowed_conversion_contracts() {
    let token = PourAuthorization::CreatePersistentBeads;
    assert_eq!(PourAuthorization::try_from(token.as_str()).unwrap(), token);
    assert_eq!(
        serde_json::from_value::<PourAuthorization>(json!(token.as_str())).unwrap(),
        token
    );
    assert_eq!(serde_json::to_value(token).unwrap(), json!(token.as_str()));
    for invalid in ["", "invalid", "createpersistentbeads"] {
        let native = PourAuthorization::try_from(invalid).unwrap_err();
        let wire = serde_json::from_value::<PourAuthorization>(json!(invalid)).unwrap_err();
        assert!(wire.to_string().contains(&native.to_string()), "{wire}");
    }
    for invalid in [json!(null), json!(false), json!(1), json!([]), json!({})] {
        serde_json::from_value::<PourAuthorization>(invalid).expect_err("non-string authorization");
    }
}
