//! Validate bd's resolved JSON before reading or writing graph state.

use crate::contract::{
    BeadComposeRequest, BeadEndpoint, BeadGraphMode, BeadGraphProvenance, BeadId, BeadRelation,
    GraphEndpoint, GraphRef, PROVENANCE_KEY, Sha256Digest, StepId,
};
use crate::error::{
    BeadComposeError, GraphFormulaUnsupportedReason as Unsupported, GraphIdField,
    GraphRelationInvalidReason as Invalid,
};
use sc_composer::{HashInput, calculate_hash};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub(super) struct CookedFormula {
    pub formula: String,
    #[serde(default)]
    pub description: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    steps: Vec<CookedStep>,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct CookedStep {
    id: String,
    title: String,
    #[serde(default)]
    needs: Vec<String>,
    #[serde(default)]
    depends_on: Vec<String>,
    #[serde(default)]
    labels: Vec<String>,
    #[serde(default)]
    metadata: Map<String, Value>,
    #[serde(flatten)]
    fields: BTreeMap<String, Value>,
}

pub(super) struct Step {
    pub id: StepId,
    pub fields: Map<String, Value>,
    pub needs: Vec<StepId>,
}

pub(super) struct ValidatedGraph {
    pub mode: BeadGraphMode,
    pub parent: Option<BeadId>,
    /// Pour root of a repour. The root is the repour target, not a provenance
    /// parent: beads converged onto it keep the identity of the original pour.
    pub root: Option<BeadId>,
    /// The request is a repour, in either pour (root) or attach (parent and ref) form.
    pub repour: bool,
    pub reference: Option<GraphRef>,
    pub formula: crate::FormulaName,
    pub description: String,
    pub revision: Sha256Digest,
    pub inputs: Sha256Digest,
    pub steps: Vec<Step>,
    pub relations: Vec<BeadRelation>,
}

/// The ownership fields shared by provenance v1 and v2.
#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Owner {
    pub mode: BeadGraphMode,
    pub formula: crate::FormulaName,
    pub step: Option<StepId>,
    #[serde(default)]
    pub parent: Option<BeadId>,
    #[serde(default, rename = "ref")]
    pub reference: Option<GraphRef>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct ProvenanceV2 {
    pub v: u32,
    #[serde(flatten)]
    pub owner: Owner,
    pub node_definition: Sha256Digest,
    pub revision: Sha256Digest,
    pub inputs: Sha256Digest,
}

impl ValidatedGraph {
    pub fn owner(&self, step: Option<StepId>) -> Owner {
        Owner {
            mode: self.mode,
            formula: self.formula.clone(),
            parent: self.parent.clone(),
            reference: self.reference.clone(),
            step,
        }
    }

    pub fn provenance_v2(&self, step: Option<&Step>) -> ProvenanceV2 {
        let mut definition = step.map_or_else(
            || json!({"type": "molecule", "title": self.formula, "description": self.description}),
            |step| Value::Object(step.fields.clone()),
        );
        if let Some(object) = definition.as_object_mut() {
            for key in ["status", "notes", "assignee"] {
                object.remove(key);
            }
        }
        let bytes = serde_json::to_vec(&definition).expect("node definition serializes");
        ProvenanceV2 {
            v: 2,
            owner: self.owner(step.map(|item| item.id.clone())),
            node_definition: digest(&bytes).expect("serde_json emits valid UTF-8"),
            revision: self.revision.clone(),
            inputs: self.inputs.clone(),
        }
    }
    pub fn provenance_value(&self, step: Option<&Step>, advanced: bool) -> Value {
        if advanced {
            json!(self.provenance_v2(step))
        } else {
            json!(self.provenance(step.map(|item| item.id.clone())))
        }
    }

    pub fn provenance(&self, step: Option<StepId>) -> BeadGraphProvenance {
        BeadGraphProvenance {
            v: 1,
            mode: self.mode,
            formula: self.formula.clone(),
            revision: self.revision.clone(),
            inputs: self.inputs.clone(),
            parent: self.parent.clone(),
            ref_: self.reference.clone(),
            step,
        }
    }
}

pub(super) fn unsupported(reason: Unsupported) -> BeadComposeError {
    BeadComposeError::GraphFormulaUnsupported { reason }
}

pub(super) fn scope(req: &BeadComposeRequest) -> Result<(), BeadComposeError> {
    for (field, expected) in [
        (
            GraphIdField::Parent,
            req.parent.as_ref().map(BeadId::as_str),
        ),
        (GraphIdField::Ref, req.ref_.as_ref().map(GraphRef::as_str)),
    ] {
        if let (Some(expected), Some(actual)) =
            (expected, req.compose_variables.get(field.as_str()))
            && actual.as_str() != Some(expected)
        {
            return Err(BeadComposeError::GraphScopeMismatch {
                field,
                value: actual.to_string(),
            });
        }
    }
    Ok(())
}

fn nonempty(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Array(v) => !v.is_empty(),
        Value::Object(v) => !v.is_empty(),
        Value::String(v) => !v.is_empty(),
        _ => true,
    }
}

pub(super) fn digest(bytes: &[u8]) -> Result<Sha256Digest, BeadComposeError> {
    let hash = calculate_hash(HashInput::TextFileBytes {
        utf8_file_bytes: bytes,
    })
    .map_err(|_error| unsupported(Unsupported::NotUtf8))?;
    Sha256Digest::new(format!("sha256:{}", hash.template()))
}

pub(super) fn validate(
    req: &BeadComposeRequest,
    cooked: CookedFormula,
    rendered: &[u8],
    mode: BeadGraphMode,
) -> Result<ValidatedGraph, BeadComposeError> {
    validate_formula_shape(req, &cooked)?;
    let mut steps = Vec::new();
    let mut ids = BTreeSet::new();
    for step in cooked.steps {
        let id = StepId::new(step.id)?;
        if !ids.insert(id.clone()) {
            return Err(unsupported(Unsupported::StepGraph));
        }
        if step.metadata.contains_key(PROVENANCE_KEY) {
            return Err(unsupported(Unsupported::ReservedMetadata));
        }
        if step.labels.iter().any(|s| s.contains(',')) {
            return Err(unsupported(Unsupported::LabelComma));
        }
        let mut fields = Map::new();
        for (key, value) in step.fields {
            match key.as_str() {
                "description" | "notes" | "type" | "priority" | "assignee" => {
                    fields.insert(key, value);
                }
                "children" | "expand_vars" | "condition" | "gate" | "on_complete" | "waits_for" => {
                    if nonempty(&value) {
                        return Err(unsupported(Unsupported::StepConstruct));
                    }
                }
                _ => return Err(unsupported(Unsupported::UnknownKey)),
            }
        }
        fields.insert("title".into(), json!(step.title));
        if !step.labels.is_empty() {
            fields.insert("labels".into(), json!(step.labels));
        }
        fields.insert("metadata".into(), Value::Object(step.metadata));
        let mut needs = Vec::new();
        for dep in step.needs.into_iter().chain(step.depends_on) {
            let dep = StepId::new(dep)?;
            if !needs.contains(&dep) {
                needs.push(dep);
            }
        }
        steps.push(Step { id, fields, needs });
    }
    validate_relations(req, &steps, &ids)?;
    let mut relations = req.relations.clone();
    relations.sort_by_cached_key(|r| {
        (
            r.from.to_string(),
            r.to.to_string(),
            serde_json::to_string(&r.kind).expect("enum serializes"),
        )
    });
    let inputs = serde_json::to_vec(&json!({"mode": mode, "relations": relations}))
        .expect("contract serializes");
    let repour = req.operation.is_repour();
    let attached = repour && req.ref_.is_some();
    Ok(ValidatedGraph {
        mode,
        parent: req.parent.clone().filter(|_| !repour || attached),
        root: req.parent.clone().filter(|_| repour && !attached),
        repour,
        reference: req.ref_.clone(),
        formula: req
            .formula_name
            .clone()
            .map_or_else(|| crate::FormulaName::new(cooked.formula), Ok)?,
        description: cooked.description,
        revision: digest(rendered)?,
        inputs: digest(&inputs)?,
        steps,
        relations: req.relations.clone(),
    })
}

fn validate_formula_shape(
    req: &BeadComposeRequest,
    cooked: &CookedFormula,
) -> Result<(), BeadComposeError> {
    if !req.bead_variables.is_empty() {
        return Err(unsupported(Unsupported::BeadVariablesSet));
    }
    if cooked.kind != "workflow" {
        return Err(unsupported(Unsupported::Composition));
    }
    for (key, value) in &cooked.extra {
        match key.as_str() {
            "vars" if nonempty(value) => return Err(unsupported(Unsupported::VarsDeclared)),
            "template" | "compose" | "advice" | "pointcuts" if nonempty(value) => {
                return Err(unsupported(Unsupported::Composition));
            }
            "vars" | "template" | "compose" | "advice" | "pointcuts" | "version"
            | "schema_version" | "source" | "phase" | "pour" | "intent" => {}
            _ => return Err(unsupported(Unsupported::UnknownKey)),
        }
    }
    if cooked.steps.is_empty() {
        return Err(unsupported(Unsupported::StepGraph));
    }
    Ok(())
}

fn validate_relations(
    req: &BeadComposeRequest,
    steps: &[Step],
    ids: &BTreeSet<StepId>,
) -> Result<(), BeadComposeError> {
    let mut pairs = BTreeSet::new();
    for step in steps {
        for dep in &step.needs {
            if !ids.contains(dep) {
                return Err(unsupported(Unsupported::StepGraph));
            }
            pairs.insert((
                GraphEndpoint::Step(step.id.clone()).to_string(),
                GraphEndpoint::Step(dep.clone()).to_string(),
            ));
        }
    }
    for (index, relation) in req.relations.iter().enumerate() {
        let invalid = |reason| BeadComposeError::GraphRelationInvalid { index, reason };
        for endpoint in [&relation.from, &relation.to] {
            if let BeadEndpoint::Step(step) = endpoint
                && !ids.contains(step)
            {
                return Err(invalid(Invalid::UnknownStep));
            }
        }
        if relation.from == relation.to {
            return Err(invalid(Invalid::SelfEdge));
        }
        if matches!(
            (&relation.from, &relation.to),
            (BeadEndpoint::Bead(_), BeadEndpoint::Bead(_))
        ) {
            return Err(invalid(Invalid::NoStep));
        }
        if matches!(
            (&relation.from, &relation.to),
            (BeadEndpoint::Step(_), BeadEndpoint::Bead(id))
                | (BeadEndpoint::Bead(id), BeadEndpoint::Step(_))
                if req.parent.as_ref() == Some(id)
        ) {
            return Err(invalid(Invalid::ParentPair));
        }
        let pair = (relation.from.to_string(), relation.to.to_string());
        if !pairs.insert(pair) {
            return Err(invalid(Invalid::Duplicate));
        }
    }
    Ok(())
}
