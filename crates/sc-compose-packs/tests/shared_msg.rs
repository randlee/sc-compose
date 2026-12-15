mod messages {
    pub const EXAMPLE: &str = "{0} / {1}";
}

#[test]
fn exported_message_macro_formats_caller_owned_constants() {
    assert_eq!(
        sc_composer::msg!(crate::messages::EXAMPLE, "value", 7),
        "value / 7"
    );
}
