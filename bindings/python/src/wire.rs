pub(crate) fn enum_string<T: serde::Serialize>(value: T) -> String {
    serde_json::to_value(value)
        .expect("library enum serialization cannot fail")
        .as_str()
        .expect("library enum serializes as a string")
        .to_owned()
}

pub(crate) fn wrap<T: Clone, U>(values: &[T], convert: impl FnMut(T) -> U) -> Vec<U> {
    values.iter().cloned().map(convert).collect()
}
