//! Typed request preflight; protocol classification never parses serializer prose.

use std::collections::BTreeMap;
use std::marker::PhantomData;

use serde::de::{IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::codes;
use crate::error::{error_code, messages, request_read_failed};
use crate::{
    BeadComposeError, BeadComposeRequest, BeadDiagnostic, BeadId, BeadOperation, BeadOutcome,
    BeadRelation, BeadStage, BeadStageOutcome, BeadStageReceipt, GraphRef, PourAuthorization,
    RefusedBeadComposeReceipt, RequestParseOutcome,
};

#[derive(Default)]
pub(crate) struct BeadVariables {
    pub(crate) values: BTreeMap<String, String>,
    pub(crate) duplicate: Option<String>,
}

struct FirstDuplicateVisitor<V> {
    expectation: &'static str,
    value: PhantomData<V>,
}

impl<'de, V> Visitor<'de> for FirstDuplicateVisitor<V>
where
    V: Deserialize<'de>,
{
    type Value = (BTreeMap<String, V>, Option<String>);

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.expectation)
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut values = BTreeMap::new();
        let mut duplicate = None;
        while let Some((key, value)) = map.next_entry::<String, V>()? {
            if values.insert(key.clone(), value).is_some() && duplicate.is_none() {
                duplicate = Some(key);
            }
        }
        Ok((values, duplicate))
    }
}

impl<'de> Deserialize<'de> for BeadVariables {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let (values, duplicate) = deserializer.deserialize_map(FirstDuplicateVisitor {
            expectation: messages::EXPECT_VARIABLES,
            value: PhantomData,
        })?;
        Ok(Self { values, duplicate })
    }
}

#[derive(Deserialize)]
struct RequestPreflight {
    #[serde(default)]
    parent: Value,
    #[serde(default, rename = "ref")]
    reference: Value,
    #[serde(default)]
    bead_variables: BeadVariables,
    #[serde(default)]
    pour_authorization: Value,
    #[serde(default)]
    relations: Value,
}

fn request_error(error: &serde_json::Error) -> BeadComposeError {
    codes::beads_request_deserialization_failed(error)
}

/// Parse JSON without rounding integers outside the supported i64/u64 range.
///
/// # Errors
/// Returns a request deserialization error for invalid JSON or an out-of-range integer.
pub fn parse_json_value(input: &str) -> Result<Value, BeadComposeError> {
    let value = serde_json::from_str(input).map_err(|error| request_error(&error))?;
    if let Some(token) = sc_composer::out_of_range_json_integer(input) {
        return Err(codes::beads_request_deserialization_failed(sc_error::fill(
            messages::INTEGER_OUT_OF_RANGE,
            &[&token],
        )));
    }
    Ok(value)
}

fn duplicate_top_level_key(input: &str) -> Result<Option<String>, BeadComposeError> {
    let mut deserializer = serde_json::Deserializer::from_str(input);
    deserializer
        .deserialize_map(FirstDuplicateVisitor::<IgnoredAny> {
            expectation: messages::EXPECT_OBJECT,
            value: PhantomData,
        })
        .map(|(_, duplicate)| duplicate)
        .map_err(|error| request_error(&error))
}

/// Load request inputs while preserving or assigning their native request stage.
///
/// # Errors
/// Returns the loader's error, assigning [`BeadStage::Request`] only when it has no stage.
pub fn request_preflight<T>(
    load: impl FnOnce() -> Result<T, sc_error::Error>,
) -> Result<T, sc_error::Error> {
    load().map_err(|error| crate::error::with_default_stage(error, BeadStage::Request))
}

/// Parse with `operation` (the CLI subcommand) overriding the request file's
/// own `operation` for every operation-dependent check.
pub(crate) fn parse_request_as(
    input: &str,
    operation: Option<BeadOperation>,
) -> Result<BeadComposeRequest, BeadComposeError> {
    request_preflight(|| {
        // Finish parsing the JSON before classifying semantic errors. The captured
        // duplicate is an exact decoded key, independent of serde's display format.
        if let Some(key) = duplicate_top_level_key(input)? {
            return Err(codes::beads_request_deserialization_failed(sc_error::fill(
                messages::DUPLICATE_FIELD,
                &[&key],
            )));
        }
        parse_json_value(input)?;
        let preflight: RequestPreflight =
            serde_json::from_str(input).map_err(|error| request_error(&error))?;
        if let Some(key) = preflight.bead_variables.duplicate {
            return Err(codes::beads_variable_key_duplicate(key));
        }
        if !preflight.pour_authorization.is_null() {
            let token = preflight
                .pour_authorization
                .as_str()
                .ok_or_else(codes::beads_pour_auth_invalid)?;
            PourAuthorization::try_from(token)?;
        }
        // Request shape and authorization take precedence over identifier grammar.
        let shape = request_shape(input, operation)?;
        let identifiers = (|| {
            if let Some(parent) = preflight.parent.as_str() {
                BeadId::new(parent)?;
            }
            if let Some(reference) = preflight.reference.as_str() {
                GraphRef::new(reference)?;
            }
            validate_endpoint_prefixes(&preflight.relations)
        })();
        if let Err(error) = identifiers {
            if error.code() == codes::BEADS_GRAPH_ID_INVALID
                && matches!(
                    shape.operation,
                    BeadOperation::Attach | BeadOperation::Pour | BeadOperation::Repour
                )
                && shape.pour_authorization.is_none()
            {
                return Err(codes::beads_pour_auth_required());
            }
            return Err(error);
        }
        deserialize_request(input, operation)
    })
}

fn request_shape(
    input: &str,
    operation: Option<BeadOperation>,
) -> Result<BeadComposeRequest, BeadComposeError> {
    let mut shape: Value = serde_json::from_str(input).map_err(|error| request_error(&error))?;
    for field in ["parent", "ref"] {
        if let Some(value) = shape.get_mut(field).filter(|value| value.is_string()) {
            *value = Value::String("valid".into());
        }
    }
    if let Some(relations) = shape.get_mut("relations").and_then(Value::as_array_mut) {
        for relation in relations {
            for field in ["from", "to"] {
                if let Some(value) = relation.get_mut(field).filter(|value| value.is_string()) {
                    *value = Value::String("bead:valid".into());
                }
            }
        }
    }
    // The placeholder copy is compact JSON, so serde's line and column would
    // point into text the caller never wrote. Parse the original first; use the
    // copy only to look past an identifier-grammar failure, and when both fail
    // report the original's error with source locations.
    match deserialize_request(input, operation) {
        Ok(request) => Ok(request),
        Err(original) => {
            deserialize_request(&shape.to_string(), operation).map_err(|_compact| original)
        }
    }
}

pub(crate) fn parse_request_with_outcome(
    input: &str,
    operation: Option<BeadOperation>,
) -> Result<RequestParseOutcome, BeadComposeError> {
    match parse_request_as(input, operation) {
        Ok(request) => Ok(RequestParseOutcome::Ready(request)),
        Err(error) => {
            if error.code() != codes::BEADS_GRAPH_ID_INVALID {
                return Err(error);
            }
            let diagnostic = BeadDiagnostic::from_error(&error);
            let shape = request_shape(input, operation)?;
            if !crate::graph::is_attach(shape.operation) {
                return Err(error);
            }
            let rendered_formula = refused_formula_path(&shape)?;
            let receipt = crate::execute::ReceiptDraft::new(
                &shape,
                rendered_formula,
                vec![BeadStageReceipt::no_process(
                    BeadStage::Validate,
                    BeadStageOutcome::Failed {
                        code: error_code(&error).into(),
                    },
                    crate::runner::excerpt(&error.to_string()),
                )],
            )
            .finish(BeadOutcome::Refused {
                code: error_code(&error).into(),
            });
            Ok(RequestParseOutcome::Refused(RefusedBeadComposeReceipt {
                receipt,
                error: diagnostic,
            }))
        }
    }
}

fn refused_formula_path(
    request: &BeadComposeRequest,
) -> Result<std::path::PathBuf, BeadComposeError> {
    let path = std::path::absolute(request.working_directory.join(&request.rendered_formula))
        .map_err(|source| request_read_failed(&request.working_directory, source))?;
    // Refusal requires no filesystem validation: normalize lexically so missing
    // templates or output directories cannot mask the native identifier error.
    let mut normalized = std::path::PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                normalized.pop();
            }
            component => normalized.push(component.as_os_str()),
        }
    }
    Ok(normalized)
}

/// Deserialize a request under its effective operation: the caller's
/// `operation` (the CLI subcommand) when given, else the request file's own.
///
/// Operation-dependent contract checks (attach `parent`/`ref`, relation
/// placement) and the legacy `formula_name` tolerance all key on the effective
/// operation. A file whose own `operation` is missing or unknown is left
/// untouched so it still fails as a malformed request. When the effective
/// operation equals the file's, the original text is parsed so serde keeps its
/// line and column locations.
fn deserialize_request(
    input: &str,
    operation: Option<BeadOperation>,
) -> Result<BeadComposeRequest, BeadComposeError> {
    let overridden = operation.and_then(|operation| {
        let mut value: Value = serde_json::from_str(input).ok()?;
        let file_operation = value.get("operation").and_then(Value::as_str)?;
        serde_json::from_value::<BeadOperation>(Value::String(file_operation.to_owned())).ok()?;
        if file_operation == operation.as_str() {
            return None;
        }
        *value.get_mut("operation")? = Value::String(operation.as_str().to_owned());
        Some(value)
    });
    let first = match &overridden {
        Some(value) => serde_json::from_value(value.clone()),
        None => serde_json::from_str(input),
    };
    match first {
        Ok(request) => Ok(request),
        Err(error) => {
            let mut value = match overridden {
                Some(value) => value,
                None => serde_json::from_str(input).map_err(|_reparse| request_error(&error))?,
            };
            let formula_name = value.get("formula_name");
            if formula_name.is_some_and(|name| !name.is_string()) {
                return Err(codes::beads_request_deserialization_failed(format!(
                    "formula_name: {error}"
                )));
            }
            let legacy_name = formula_name.and_then(Value::as_str).map(str::to_owned);
            let effective = operation.or_else(|| {
                value
                    .get("operation")
                    .and_then(|name| serde_json::from_value(name.clone()).ok())
            });
            if let (Some(name), Some(effective)) = (legacy_name, effective)
                && !crate::graph::is_attach(effective)
            {
                value
                    .as_object_mut()
                    .expect("JSON object")
                    .remove("formula_name");
                // Report the original typed parse error, not the retry's.
                let mut request: BeadComposeRequest =
                    serde_json::from_value(value).map_err(|_retry| request_error(&error))?;
                request.formula_name = crate::FormulaName::for_operation(effective, name)?;
                return Ok(request);
            }
            Err(request_error(&error))
        }
    }
}

fn validate_endpoint_prefixes(relations: &Value) -> Result<(), BeadComposeError> {
    if let Some(relations) = relations.as_array() {
        for relation in relations {
            for field in ["from", "to"] {
                if let Some(value) = relation.get(field).and_then(Value::as_str) {
                    crate::BeadEndpoint::try_from(value.to_owned())?;
                }
            }
        }
    }
    Ok(())
}

/// Parse relation JSON, preserving request endpoint errors.
///
/// # Errors
/// Returns an invalid-endpoint or request-deserialization error for malformed data.
pub fn parse_relations(value: Value) -> Result<Vec<BeadRelation>, BeadComposeError> {
    validate_endpoint_prefixes(&value)?;
    serde_json::from_value(value).map_err(|error| request_error(&error))
}
