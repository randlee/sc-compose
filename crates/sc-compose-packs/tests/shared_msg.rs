mod messages {
    pub const EXAMPLE: &str = "{first} / {second}";
}

#[test]
fn exported_message_macro_formats_caller_owned_constants() {
    assert_eq!(
        sc_error::fill(crate::messages::EXAMPLE, &[&"value", &7]),
        "value / 7"
    );
}
