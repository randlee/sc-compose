use super::{VarFileDecodeError, json, yaml};

pub(super) type DecodedVarObject = Vec<(
    Result<String, crate::ComposeError>,
    Result<crate::InputValue, crate::InvalidInputValueError>,
)>;

pub(super) enum DecodedInput {
    Json(serde_json::Value),
    Yaml(serde_yaml::Value),
}

pub(super) fn decode_var_file(contents: &str) -> Result<DecodedVarObject, VarFileDecodeError> {
    match decode_input(contents)? {
        DecodedInput::Json(value) => json::decode_json_object(value),
        DecodedInput::Yaml(value) => yaml::decode_yaml_object(value),
    }
}

pub(super) fn decode_input(contents: &str) -> Result<DecodedInput, VarFileDecodeError> {
    if let Ok(value) = json::parse_json_value_rejecting_duplicate_keys(contents) {
        if let Some(value) = out_of_range_integer(contents) {
            return Err(VarFileDecodeError::OutOfRangeInteger { value });
        }
        return Ok(DecodedInput::Json(value));
    }
    let value = serde_yaml::from_str::<serde_yaml::Value>(contents).map_err(|error| {
        match out_of_range_integer(contents) {
            Some(value) => VarFileDecodeError::OutOfRangeInteger { value },
            None => VarFileDecodeError::InvalidFormat(error),
        }
    })?;
    if let Some((line, column)) = yaml::find_yaml_merge_key(contents) {
        return Err(VarFileDecodeError::UnsupportedYamlMergeKey { line, column });
    }
    Ok(DecodedInput::Yaml(value))
}

/// Walks a YAML document the parser has already resolved (anchors, tags, radix, keys) and
/// records the first integer outside `i64..=u64`.
#[derive(Clone, Copy)]
struct IntegerRange<'a>(&'a std::cell::RefCell<Option<String>>);

impl IntegerRange<'_> {
    fn record<E: serde::de::Error>(self, value: &impl ToString) -> Result<(), E> {
        *self.0.borrow_mut() = Some(value.to_string());
        Err(E::custom("integer outside the representable range"))
    }
}

impl<'de> serde::de::DeserializeSeed<'de> for IntegerRange<'_> {
    type Value = ();
    fn deserialize<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> serde::de::Visitor<'de> for IntegerRange<'_> {
    type Value = ();
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("any YAML value")
    }
    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_i128<E: serde::de::Error>(self, v: i128) -> Result<(), E> {
        match (i64::try_from(v), u64::try_from(v)) {
            (Err(_), Err(_)) => self.record(&v),
            _ => Ok(()),
        }
    }
    fn visit_u128<E: serde::de::Error>(self, v: u128) -> Result<(), E> {
        match u64::try_from(v) {
            Err(_) => self.record(&v),
            Ok(_) => Ok(()),
        }
    }
    fn visit_some<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }
    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        while seq.next_element_seed(self)?.is_some() {}
        Ok(())
    }
    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while map.next_entry_seed(self, self)?.is_some() {}
        Ok(())
    }
    fn visit_enum<A: serde::de::EnumAccess<'de>>(self, data: A) -> Result<(), A::Error> {
        use serde::de::VariantAccess;
        let ((), variant) = data.variant_seed(self)?;
        variant.newtype_variant_seed(self)
    }
}

/// The out-of-range integer the YAML parser resolved in `contents`, if any.
pub(super) fn out_of_range_integer(contents: &str) -> Option<String> {
    use serde::de::DeserializeSeed;
    let found = std::cell::RefCell::new(None);
    let _ = IntegerRange(&found).deserialize(serde_yaml::Deserializer::from_str(contents));
    found.into_inner()
}
