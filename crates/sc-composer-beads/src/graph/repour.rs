//! Convergent repour: find the beads of an earlier pour and diff plan-owned fields.
//!
//! A repour targets the pour root. The existing step beads are the root's
//! children whose provenance names the same formula and a step id; no other
//! child is adopted. Only fields the plan owns are compared: title,
//! description, design, acceptance criteria, priority, additional labels and
//! plan metadata keys. Runtime state (status, notes, assignee, close state)
//! and every field the plan does not mention are never read as drift and never
//! written.

use super::plan::{GraphReader, PlannedWrite, WritePhase};
use super::validate::{Owner, ValidatedGraph};
use crate::GraphField;
use crate::contract::{BeadGraphMode, BeadId, PROVENANCE_KEY, StepId};
use crate::error::{BeadComposeError, GraphConflictReason};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const REMOVED_LABEL: &str = "repour:removed";

fn owner(row: &Value) -> Option<Owner> {
    let raw = row.get("metadata")?.get(PROVENANCE_KEY)?;
    serde_json::from_value(raw.clone()).ok()
}

/// The stored beads of an earlier pour, found through its root.
pub(super) struct Existing {
    /// Plan steps that already have a bead.
    pub ids: BTreeMap<StepId, BeadId>,
    /// Poured beads whose step is no longer in the plan.
    pub retained: Vec<(StepId, BeadId)>,
    /// Stored rows of the root and every poured bead, as read.
    pub rows: BTreeMap<BeadId, Value>,
}

fn conflict(id: &BeadId, reason: GraphConflictReason) -> BeadComposeError {
    BeadComposeError::GraphConflict {
        id: id.clone(),
        reason,
    }
}

/// Read the root and its poured children, refusing a root that is not the
/// molecule of this formula.
pub(super) fn discover(
    v: &ValidatedGraph,
    root: &BeadId,
    reader: &mut impl GraphReader,
) -> Result<Existing, BeadComposeError> {
    let mut rows = reader.issues(std::slice::from_ref(root))?;
    let root_row = rows
        .remove(root)
        .ok_or_else(|| BeadComposeError::GraphParentNotFound {
            parent: root.clone(),
        })?;
    match owner(&root_row) {
        None => return Err(conflict(root, GraphConflictReason::NotOwned)),
        Some(owner)
            if owner.mode != BeadGraphMode::Pour
                || owner.formula != v.formula
                || owner.step.is_some() =>
        {
            return Err(conflict(root, GraphConflictReason::ProvenanceDiffers));
        }
        Some(_) => {}
    }
    let mut existing = Existing {
        ids: BTreeMap::new(),
        retained: Vec::new(),
        rows: BTreeMap::from([(root.clone(), root_row)]),
    };
    for (id, row) in reader.children(root)? {
        let Some(Owner {
            mode: BeadGraphMode::Pour,
            formula,
            step: Some(step),
            ..
        }) = owner(&row)
        else {
            continue;
        };
        if formula != v.formula {
            continue;
        }
        if v.steps.iter().any(|planned| planned.id == step) {
            if existing.ids.insert(step, id.clone()).is_some() {
                return Err(conflict(&id, GraphConflictReason::ProvenanceDiffers));
            }
        } else {
            existing.retained.push((step, id.clone()));
        }
        existing.rows.insert(id, row);
    }
    Ok(existing)
}

/// Find the beads of an earlier attach of the same formula and `ref`.
///
/// Ids are deterministic, so a planned step is matched by id and must be owned
/// by this attachment: same mode, formula, parent, ref and step. Whether its
/// node definition or revision changed is not ownership; that is an update.
/// Siblings of the same attachment that the plan no longer names are retained.
pub(super) fn discover_attach(
    v: &ValidatedGraph,
    ids: &BTreeMap<StepId, BeadId>,
    found: &BTreeMap<BeadId, Value>,
    reader: &mut impl GraphReader,
) -> Result<Existing, BeadComposeError> {
    let mut existing = Existing {
        ids: BTreeMap::new(),
        retained: Vec::new(),
        rows: BTreeMap::new(),
    };
    for step in &v.steps {
        let Some((id, row)) = ids.get(&step.id).and_then(|id| Some((id, found.get(id)?))) else {
            continue;
        };
        let owned = match owner(row) {
            None => return Err(conflict(id, GraphConflictReason::NotOwned)),
            Some(owner) => attach_identity(v, &owner, Some(&step.id)),
        };
        if !owned {
            return Err(conflict(id, GraphConflictReason::ProvenanceDiffers));
        }
        existing.ids.insert(step.id.clone(), id.clone());
        existing.rows.insert(id.clone(), row.clone());
    }
    if let Some(parent) = &v.parent {
        for (id, row) in reader.children(parent)? {
            let Some(Owner {
                step: Some(step), ..
            }) = owner(&row).filter(|owner| attach_identity(v, owner, owner.step.as_ref()))
            else {
                continue;
            };
            if !v.steps.iter().any(|planned| planned.id == step) {
                existing.retained.push((step, id.clone()));
                existing.rows.insert(id, row);
            }
        }
    }
    Ok(existing)
}

fn attach_identity(v: &ValidatedGraph, owner: &Owner, step: Option<&StepId>) -> bool {
    *owner == v.owner(step.cloned())
}

/// A plan-owned edit, shared by command construction and change reporting.
struct FieldEdit {
    field: GraphField,
    args: Vec<String>,
    after: Value,
}

impl FieldEdit {
    fn new(field: GraphField, after: Value) -> Self {
        let value = match &after {
            Value::String(text) => text.clone(),
            value => value.to_string(),
        };
        Self {
            field,
            args: vec![format!("{}={value}", field.as_flag())],
            after,
        }
    }

    fn change(&self, id: &BeadId, row: &Value) -> crate::GraphChange {
        crate::GraphChange::FieldChange {
            bead: id.clone(),
            status: row_status(row),
            field: self.field,
            before: row.get(self.field.as_str()).cloned().unwrap_or(Value::Null),
            after: self.after.clone(),
        }
    }
}

/// The `bd update` edits that bring `row` in line with the plan `fields`, and
/// the metadata object the bead holds once they are applied.
///
/// A field the plan states, including an explicitly empty one, is applied; a
/// field the plan does not state is left alone.
fn field_edits(
    fields: &Map<String, Value>,
    row: &Value,
    restore: bool,
) -> (Vec<FieldEdit>, Map<String, Value>) {
    let mut edits = Vec::new();
    for field in [
        GraphField::Title,
        GraphField::Description,
        GraphField::Design,
        GraphField::AcceptanceCriteria,
    ] {
        let key = field.as_str();
        let stored = row.get(key).and_then(Value::as_str).unwrap_or_default();
        if let Some(want) = fields.get(key).and_then(Value::as_str)
            && want != stored
        {
            edits.push(FieldEdit::new(field, Value::String(want.into())));
        }
    }
    let priority = fields.get("priority").and_then(|value| {
        value.as_i64().or_else(|| {
            value
                .as_str()
                .and_then(|text| text.trim_start_matches(['P', 'p']).parse().ok())
        })
    });
    if let Some(want) = priority
        && row.get("priority").and_then(Value::as_i64) != Some(want)
    {
        edits.push(FieldEdit::new(GraphField::Priority, Value::from(want)));
    }
    let mut labels = label_edit(fields, row, restore);
    let restoration_only = labels.as_ref().is_some_and(|edit| {
        edit.args
            .first()
            .is_some_and(|arg| arg.starts_with("--remove-label="))
    });
    if !restoration_only {
        edits.extend(labels.take());
    }
    let want = fields.get("metadata").and_then(Value::as_object);
    let (merged, changed) = merge_metadata(row, want);
    if changed {
        edits.push(FieldEdit::new(
            GraphField::Metadata,
            Value::Object(merged.clone()),
        ));
    }
    edits.extend(labels);
    (edits, merged)
}

/// Compute the final label state once, retaining runtime labels and removing
/// the retention marker only when its step is active again.
fn label_edit(fields: &Map<String, Value>, row: &Value, restore: bool) -> Option<FieldEdit> {
    let mut after = row
        .get("labels")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let stored: BTreeSet<_> = after
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let mut args = Vec::new();
    for label in fields
        .get("labels")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|label| !stored.contains(*label))
    {
        args.push(format!("--add-label={label}"));
        let value = Value::String(label.into());
        if !after.contains(&value) {
            after.push(value);
        }
    }
    if restore {
        args.push(format!("--remove-label={REMOVED_LABEL}"));
        after.retain(|label| label != REMOVED_LABEL);
    }
    (!args.is_empty()).then_some(FieldEdit {
        field: GraphField::Labels,
        args,
        after: Value::Array(after),
    })
}

/// Merge `want` into the stored metadata object, keeping every other key.
fn merge_metadata(row: &Value, want: Option<&Map<String, Value>>) -> (Map<String, Value>, bool) {
    let mut merged = row
        .get("metadata")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut changed = false;
    for (key, value) in want.into_iter().flatten() {
        if merged.get(key) != Some(value) {
            merged.insert(key.clone(), value.clone());
            changed = true;
        }
    }
    (merged, changed)
}

/// Updates for the root and every existing step bead whose plan fields or
/// provenance drifted.
///
/// Provenance is written after the plan fields in a call of its own. A bead
/// whose fields changed but whose provenance did not yet catch up is
/// recognised as out of date by the next run, which finishes it.
pub(super) fn node_updates(v: &ValidatedGraph, existing: &Existing) -> Vec<(BeadId, PlannedWrite)> {
    let mut targets = Vec::new();
    if let Some(root) = &v.root {
        let mut molecule = Map::new();
        molecule.insert("title".into(), Value::String(v.formula.to_string()));
        molecule.insert("description".into(), Value::String(v.description.clone()));
        targets.push((root, molecule, v.provenance_v2(None)));
    }
    for step in &v.steps {
        if let Some(id) = existing.ids.get(&step.id) {
            targets.push((id, step.fields.clone(), v.provenance_v2(Some(step))));
        }
    }
    let mut updates = Vec::new();
    for (id, fields, expected) in targets {
        let Some(row) = existing.rows.get(id) else {
            continue;
        };
        let active_step = v
            .steps
            .iter()
            .any(|step| existing.ids.get(&step.id) == Some(id));
        let (edits, stored) = field_edits(&fields, row, active_step && has_removed_label(row));
        let changes = edits.iter().map(|edit| edit.change(id, row)).collect();
        let (mut args, removals): (Vec<_>, Vec<_>) = edits
            .into_iter()
            .flat_map(|edit| edit.args)
            .partition(|arg| !arg.starts_with("--remove-label="));
        args.extend(removals);
        let mut writes = Vec::new();
        if !args.is_empty() {
            let mut command = vec!["update".into()];
            command.extend(args);
            command.extend(["--".into(), id.to_string()]);
            writes.push(PlannedWrite::command(command, changes, WritePhase::Update));
        }
        let mut after = row.clone();
        after["metadata"] = Value::Object(stored);
        let want = provenance(&expected);
        let (merged, stale) = merge_metadata(&after, Some(&want));
        if stale {
            writes.push(PlannedWrite::command(
                vec![
                    "update".into(),
                    format!("--metadata={}", Value::Object(merged)),
                    "--".into(),
                    id.to_string(),
                ],
                Vec::new(),
                WritePhase::Update,
            ));
        }
        updates.extend(writes.into_iter().map(|write| (id.clone(), write)));
    }
    updates
}

pub(super) fn has_removed_label(row: &Value) -> bool {
    row.get("labels")
        .and_then(Value::as_array)
        .is_some_and(|labels| labels.iter().any(|label| label == REMOVED_LABEL))
}

fn provenance(value: &impl serde::Serialize) -> Map<String, Value> {
    let mut object = Map::new();
    object.insert(
        PROVENANCE_KEY.into(),
        serde_json::to_value(value).expect("provenance serializes"),
    );
    object
}

/// Runtime status as reported by bd, shared by retained and changed node reports.
pub(super) fn row_status(row: &Value) -> String {
    row.get("status")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_owned()
}
