//! Read-only conflict planning; only a pending create can reach the writer.

use super::repour::{self, Existing};
use super::validate::{ProvenanceV2, Step, ValidatedGraph};
use crate::contract::{
    BeadDependencyType, BeadEdgeAction, BeadEndpoint, BeadGraph, BeadGraphEdge, BeadGraphMode,
    BeadGraphNode, BeadGraphProvenance, BeadId, BeadNodeAction, GraphDependencyType, GraphEndpoint,
    MissingEdge, PROVENANCE_KEY, StepId,
};
use crate::error::{BeadComposeError, GraphConflictReason, GraphRelationInvalidReason};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) trait GraphReader {
    fn issues(&mut self, ids: &[BeadId]) -> Result<BTreeMap<BeadId, Value>, BeadComposeError>;
    fn dependencies(
        &mut self,
        id: &BeadId,
    ) -> Result<Vec<(BeadId, GraphDependencyType)>, BeadComposeError>;
    fn dependents(
        &mut self,
        _id: &BeadId,
    ) -> Result<Vec<(BeadId, GraphDependencyType)>, BeadComposeError> {
        Ok(Vec::new())
    }
    /// The stored rows of the direct children of `root`, keyed by bead id.
    fn children(&mut self, root: &BeadId) -> Result<BTreeMap<BeadId, Value>, BeadComposeError>;
}

pub(super) enum GraphPlan {
    Noop(BeadGraph),
    Create(PendingCreate),
}

/// Everything an apply writes: new nodes, edges among existing beads and
/// plan-owned field updates of existing beads.
pub(super) struct PendingCreate {
    pub(super) graph: BeadGraph,
    pub(super) payload: Value,
    pub(super) keys: BTreeMap<PlanKey, Option<StepId>>,
    pub(super) endpoints: Vec<(PlannedEndpoint, PlannedEndpoint)>,
    pub(super) writes: Vec<PlannedWrite>,
}

pub(super) struct PlannedWrite {
    pub args: Vec<String>,
    pub changes: Vec<crate::GraphChange>,
    pub kind: WriteKind,
    pub phase: WritePhase,
}

#[derive(Clone, Copy)]
pub(super) enum WriteKind {
    Command,
    CreateGraph,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum WritePhase {
    Remove,
    Create,
    Update,
    Add,
}

impl PlannedWrite {
    pub(super) fn command(
        args: Vec<String>,
        changes: Vec<crate::GraphChange>,
        phase: WritePhase,
    ) -> Self {
        Self {
            args,
            changes,
            kind: WriteKind::Command,
            phase,
        }
    }

    fn create(changes: Vec<crate::GraphChange>) -> Self {
        Self {
            args: vec!["bd create --graph".into()],
            changes,
            kind: WriteKind::CreateGraph,
            phase: WritePhase::Create,
        }
    }
}

impl PendingCreate {
    fn create_write_mut(&mut self) -> &mut PlannedWrite {
        self.writes
            .iter_mut()
            .find(|write| matches!(write.kind, WriteKind::CreateGraph))
            .expect("planned endpoint requires a create write")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct PlanKey(String);

impl PlanKey {
    fn root() -> Self {
        Self("_root".to_owned())
    }

    fn step(step: &StepId, attach: bool) -> Self {
        if attach {
            Self(step.to_string())
        } else {
            Self(crate::contract::GraphEndpoint::Step(step.clone()).to_string())
        }
    }

    fn as_str(&self) -> &str {
        &self.0
    }
}

/// Keep identities until apply returns ids; receipt strings are only presentation.
#[derive(Clone)]
pub(super) enum PlannedEndpoint {
    Named(BeadEndpoint),
    Root,
}

impl PlannedEndpoint {
    pub(super) fn resolve(&self, graph: &BeadGraph) -> Option<GraphEndpoint> {
        match self {
            Self::Named(BeadEndpoint::Bead(id)) => Some(GraphEndpoint::Bead(id.clone())),
            Self::Named(BeadEndpoint::Step(step)) => {
                graph.ids.get(step).cloned().map(GraphEndpoint::Bead)
            }
            Self::Root => graph.parent.clone().map(GraphEndpoint::Bead),
        }
    }
}

enum Endpoint {
    Existing {
        display: GraphEndpoint,
        id: BeadId,
    },
    Planned {
        display: GraphEndpoint,
        key: PlanKey,
        planned: PlannedEndpoint,
    },
}

impl Endpoint {
    fn display(&self) -> &GraphEndpoint {
        match self {
            Self::Existing { display, .. } | Self::Planned { display, .. } => display,
        }
    }

    fn planned(&self) -> PlannedEndpoint {
        match self {
            Self::Existing { id, .. } => PlannedEndpoint::Named(BeadEndpoint::Bead(id.clone())),
            Self::Planned { planned, .. } => planned.clone(),
        }
    }
}

struct EdgePlanner<'a> {
    existing_edges: &'a ExistingEdges,
    absent: &'a mut Vec<MissingEdge>,
    pending: &'a mut PendingCreate,
    declared: &'a mut BTreeSet<(BeadId, BeadId)>,
    repoured: bool,
}

impl EdgePlanner<'_> {
    fn add_edge(
        &mut self,
        from: &Endpoint,
        to: &Endpoint,
        kind: &GraphDependencyType,
    ) -> Result<bool, BeadComposeError> {
        self.pending.endpoints.push((from.planned(), to.planned()));
        let existing = check_edge(from, to, kind, self.existing_edges, self.absent)?;
        note_edge(
            from,
            to,
            kind,
            existing,
            self.repoured,
            self.pending,
            self.declared,
        );
        if *kind != GraphDependencyType::ParentChild
            && !existing
            && self.repoured
            && (matches!(from, Endpoint::Planned { .. }) || matches!(to, Endpoint::Planned { .. }))
        {
            let change = crate::GraphChange::AddEdge {
                from: from.display().clone(),
                to: to.display().clone(),
                kind: kind.clone(),
            };
            self.pending.graph.changes.push(change.clone());
            self.pending.create_write_mut().changes.push(change);
        }
        self.pending.graph.edges.push(BeadGraphEdge {
            from: from.display().clone(),
            to: to.display().clone(),
            kind: kind.clone(),
            action: if existing {
                BeadEdgeAction::Existing
            } else {
                BeadEdgeAction::Add
            },
        });
        Ok(matches!(from, Endpoint::Planned { .. }) || matches!(to, Endpoint::Planned { .. }))
    }
}

fn endpoint(
    ep: &BeadEndpoint,
    ids: &BTreeMap<StepId, BeadId>,
    missing: &BTreeSet<StepId>,
    attach: bool,
) -> Endpoint {
    match ep {
        BeadEndpoint::Bead(id) => Endpoint::Existing {
            display: GraphEndpoint::Bead(id.clone()),
            id: id.clone(),
        },
        BeadEndpoint::Step(step) => match (missing.contains(step), ids.get(step)) {
            (false, Some(id)) => Endpoint::Existing {
                display: GraphEndpoint::Bead(id.clone()),
                id: id.clone(),
            },
            _ => Endpoint::Planned {
                display: ids.get(step).map_or_else(
                    || GraphEndpoint::Step(step.clone()),
                    |id| GraphEndpoint::Bead(id.clone()),
                ),
                key: PlanKey::step(step, attach),
                planned: PlannedEndpoint::Named(ep.clone()),
            },
        },
    }
}

pub(super) fn plan(
    v: &ValidatedGraph,
    advanced: bool,
    reader: &mut impl GraphReader,
) -> Result<GraphPlan, BeadComposeError> {
    // A repour anchors new nodes under the pour root exactly as attach does
    // under its parent: no root node is created and step keys are bare.
    let rooted = v.mode == BeadGraphMode::Attach || v.root.is_some();
    let (mut ids, requested) = requested_beads(v)?;
    let mut found = if requested.is_empty() {
        BTreeMap::new()
    } else {
        reader.issues(&requested.into_iter().collect::<Vec<_>>())?
    };
    let mut existing = match &v.root {
        Some(root) => Some(repour::discover(v, root, reader)?),
        None => None,
    };
    if let Some(existing) = &existing {
        ids.clone_from(&existing.ids);
        found.extend(existing.rows.clone());
    }
    if let Some(parent) = &v.parent
        && !found.contains_key(parent)
    {
        return Err(BeadComposeError::GraphParentNotFound {
            parent: parent.clone(),
        });
    }
    check_relation_endpoints(v, &found)?;
    if v.repour && v.root.is_none() {
        // An attach repour matches its beads by their deterministic ids.
        existing = Some(repour::discover_attach(v, &ids, &found, reader)?);
    }
    let missing = if let Some(existing) = &existing {
        // Existing step beads were matched by their ownership, not by id alone.
        v.steps
            .iter()
            .filter(|step| !existing.ids.contains_key(&step.id))
            .map(|step| step.id.clone())
            .collect()
    } else {
        check_ownership(v, advanced, &ids, &found)?
    };
    let mut pending = create_nodes(v, advanced, &ids, &missing, rooted);
    let edges = plan_edges(
        v,
        (&ids, &missing),
        rooted,
        advanced,
        existing.as_ref(),
        reader,
        &mut pending,
    )?;
    if let Some(payload) = pending.payload.as_object_mut() {
        payload.insert("edges".into(), json!(edges));
    }
    if let Some(existing) = existing {
        mark_repour(v, &existing, &mut pending);
    }
    pending.writes.sort_by_key(|write| write.phase);
    if pending.writes.is_empty() {
        Ok(GraphPlan::Noop(pending.graph))
    } else {
        Ok(GraphPlan::Create(pending))
    }
}

/// The deterministic attach ids and every bead the plan must read.
fn requested_beads(
    v: &ValidatedGraph,
) -> Result<(BTreeMap<StepId, BeadId>, BTreeSet<BeadId>), BeadComposeError> {
    let mut ids = BTreeMap::new();
    let mut requested = BTreeSet::new();
    if let (Some(parent), Some(reference)) = (&v.parent, &v.reference) {
        requested.insert(parent.clone());
        for step in &v.steps {
            let id = BeadId::new(format!("{parent}.{reference}-{}", step.id))?;
            requested.insert(id.clone());
            ids.insert(step.id.clone(), id);
        }
    }
    for relation in &v.relations {
        for ep in [&relation.from, &relation.to] {
            if let BeadEndpoint::Bead(id) = ep {
                requested.insert(id.clone());
            }
        }
    }
    Ok((ids, requested))
}

/// A relation to a bead that does not exist is refused before any write.
fn check_relation_endpoints(
    v: &ValidatedGraph,
    found: &BTreeMap<BeadId, Value>,
) -> Result<(), BeadComposeError> {
    for (index, relation) in v.relations.iter().enumerate() {
        for ep in [&relation.from, &relation.to] {
            if let BeadEndpoint::Bead(id) = ep
                && !found.contains_key(id)
            {
                return Err(BeadComposeError::GraphRelationInvalid {
                    index,
                    reason: GraphRelationInvalidReason::BeadNotFound,
                });
            }
        }
    }
    Ok(())
}

/// Record a repour's field updates, retained nodes and backup on the plan.
fn mark_repour(v: &ValidatedGraph, existing: &Existing, pending: &mut PendingCreate) {
    let updates = repour::node_updates(v, existing);
    pending.graph.changes.extend(
        updates
            .iter()
            .flat_map(|(_, write)| write.changes.iter().cloned()),
    );
    for (id, _) in &updates {
        if let Some(node) = pending
            .graph
            .nodes
            .iter_mut()
            .find(|node| node.id.as_ref() == Some(id))
        {
            node.action = BeadNodeAction::Update;
        }
    }
    pending
        .writes
        .extend(updates.into_iter().map(|(_, write)| write));
    for (step, id) in &existing.retained {
        let row = &existing.rows[id];
        let status = repour::row_status(row);
        let change = crate::GraphChange::MarkRemovedNode {
            bead: id.clone(),
            status,
            remove_command: format!("bd delete -- {}", crate::error::shell_quote(id.as_str())),
        };
        pending.graph.changes.push(change.clone());
        if !repour::has_removed_label(row) {
            pending.writes.push(PlannedWrite::command(
                vec![
                    "update".into(),
                    format!("--add-label={}", repour::REMOVED_LABEL),
                    "--".into(),
                    id.to_string(),
                ],
                vec![change],
                WritePhase::Update,
            ));
        }
        pending.graph.nodes.push(BeadGraphNode {
            step: Some(step.clone()),
            id: Some(id.clone()),
            action: BeadNodeAction::Retained,
        });
    }
}

fn check_ownership(
    v: &ValidatedGraph,
    advanced: bool,
    ids: &BTreeMap<StepId, BeadId>,
    found: &BTreeMap<BeadId, Value>,
) -> Result<BTreeSet<StepId>, BeadComposeError> {
    let mut missing = BTreeSet::new();
    for step in &v.steps {
        if let Some((id, bead)) = ids
            .get(&step.id)
            .and_then(|id| found.get(id).map(|bead| (id, bead)))
        {
            let provenance = bead.get("metadata").and_then(|m| m.get(PROVENANCE_KEY));
            let reason = match provenance {
                None => Some(GraphConflictReason::NotOwned),
                Some(raw) if advanced => {
                    match serde_json::from_value::<ProvenanceV2>(raw.clone()) {
                        Ok(actual) => {
                            let expected = v.provenance_v2(Some(step));
                            if actual.v == 2
                                && actual.owner == expected.owner
                                && actual.node_definition == expected.node_definition
                            {
                                None
                            } else {
                                Some(GraphConflictReason::ProvenanceDiffers)
                            }
                        }
                        Err(_) if raw.get("v").and_then(Value::as_u64) == Some(1) => {
                            Some(GraphConflictReason::MigrationProofMissing)
                        }
                        Err(_) => Some(GraphConflictReason::ProvenanceDiffers),
                    }
                }
                Some(raw) => match serde_json::from_value::<BeadGraphProvenance>(raw.clone()) {
                    Ok(actual) if actual == v.provenance(Some(step.id.clone())) => None,
                    _ => Some(GraphConflictReason::ProvenanceDiffers),
                },
            };
            if let Some(reason) = reason {
                return Err(BeadComposeError::GraphConflict {
                    id: id.clone(),
                    reason,
                });
            }
        } else {
            missing.insert(step.id.clone());
        }
    }
    Ok(missing)
}

fn create_nodes(
    v: &ValidatedGraph,
    advanced: bool,
    ids: &BTreeMap<StepId, BeadId>,
    missing: &BTreeSet<StepId>,
    attach: bool,
) -> PendingCreate {
    let mut graph = BeadGraph {
        mode: v.mode,
        parent: anchor(v).cloned(),
        ref_: v.reference.clone(),
        formula: v.formula.clone(),
        revision: v.revision.clone(),
        plan_path: None,
        ids: ids.clone(),
        nodes: Vec::new(),
        edges: Vec::new(),
        changes: Vec::new(),
    };
    let mut nodes = Vec::new();
    let mut keys = BTreeMap::new();
    if let Some(root) = &v.root {
        graph.nodes.push(BeadGraphNode {
            step: None,
            id: Some(root.clone()),
            action: BeadNodeAction::Existing,
        });
    } else if !attach {
        let root_key = PlanKey::root();
        let provenance = v.provenance_value(None, advanced);
        nodes.push(json!({"key":root_key.as_str(),"type":"molecule","title":v.formula,"description":v.description,"metadata":{PROVENANCE_KEY:provenance}}));
        keys.insert(root_key, None);
        graph.nodes.push(BeadGraphNode {
            step: None,
            id: None,
            action: BeadNodeAction::Create,
        });
    }
    for step in &v.steps {
        let create = missing.contains(&step.id);
        graph.nodes.push(BeadGraphNode {
            step: Some(step.id.clone()),
            id: ids.get(&step.id).cloned(),
            action: if create {
                BeadNodeAction::Create
            } else {
                BeadNodeAction::Existing
            },
        });
        if create {
            if v.repour {
                graph.changes.push(crate::GraphChange::AddNode {
                    step: step.id.clone(),
                });
            }
            let (key, fields) = create_step(v, advanced, step, ids.get(&step.id), attach);
            nodes.push(fields);
            keys.insert(key, Some(step.id.clone()));
        }
    }
    let writes = if keys.is_empty() {
        Vec::new()
    } else {
        vec![PlannedWrite::create(graph.changes.clone())]
    };
    PendingCreate {
        graph,
        payload: json!({"nodes": nodes}),
        endpoints: Vec::new(),
        writes,
        keys,
    }
}

/// The bead new nodes hang under: the attach parent or the repour root.
fn anchor(v: &ValidatedGraph) -> Option<&BeadId> {
    v.parent.as_ref().or(v.root.as_ref())
}

fn create_step(
    v: &ValidatedGraph,
    advanced: bool,
    step: &Step,
    id: Option<&BeadId>,
    attach: bool,
) -> (PlanKey, Value) {
    let mut fields = step.fields.clone();
    let key = PlanKey::step(&step.id, attach);
    fields.insert("key".into(), json!(key.as_str()));
    if let Some(id) = id {
        fields.insert("id".into(), json!(id));
    }
    if let Some(parent) = anchor(v) {
        fields.insert("parent_id".into(), json!(parent));
    } else {
        fields.insert("parent_key".into(), json!("_root"));
    }
    let metadata = fields
        .entry("metadata")
        .or_insert_with(|| Value::Object(Map::default()));
    let provenance = v.provenance_value(Some(step), advanced);
    match metadata {
        Value::Object(metadata) => {
            metadata.insert(PROVENANCE_KEY.into(), provenance);
        }
        _ => unreachable!("validated metadata is always an object"),
    }
    (key, Value::Object(fields))
}

fn plan_edges(
    v: &ValidatedGraph,
    (ids, missing): (&BTreeMap<StepId, BeadId>, &BTreeSet<StepId>),
    attach: bool,
    advanced: bool,
    repoured: Option<&Existing>,
    reader: &mut impl GraphReader,
    pending: &mut PendingCreate,
) -> Result<Vec<Value>, BeadComposeError> {
    let (planned_edges, existing_edges) = read_edges(v, ids, missing, attach, repoured, reader)?;
    let (absent, edges, declared) = {
        let mut absent = Vec::new();
        let mut edges = Vec::new();
        let mut declared = BTreeSet::new();
        let mut edge_planner = EdgePlanner {
            existing_edges: &existing_edges,
            absent: &mut absent,
            pending,
            declared: &mut declared,
            repoured: repoured.is_some(),
        };
        for (from, to, kind) in planned_edges {
            let from = endpoint(&from, ids, missing, attach);
            let to = endpoint(&to, ids, missing, attach);
            if edge_planner.add_edge(&from, &to, &kind)? {
                edges.push(planned_edge_json(&from, &to, &kind));
            }
        }
        plan_parent_edges(v, ids, missing, attach, &mut edge_planner)?;
        (absent, edges, declared)
    };
    if let Some(existing) = repoured {
        note_revision_edges(existing, &existing_edges, &declared, pending);
    }
    validate_post_delta_cycles(pending, &existing_edges)?;
    if advanced {
        Ok(edges)
    } else {
        finish_edges(absent, edges)
    }
}

fn note_revision_edges(
    existing: &Existing,
    existing_edges: &ExistingEdges,
    declared: &BTreeSet<(BeadId, BeadId)>,
    pending: &mut PendingCreate,
) {
    let owned: BTreeSet<_> = existing.rows.keys().cloned().collect();
    for ((from, to), kind) in existing_edges {
        if *kind == GraphDependencyType::ParentChild {
            continue;
        }
        let inside_from = owned.contains(from);
        let inside_to = owned.contains(to);
        if inside_from && inside_to && !declared.contains(&(from.clone(), to.clone())) {
            let change = crate::GraphChange::RemoveInternalEdge {
                from: from.clone(),
                to: to.clone(),
                kind: kind.clone(),
            };
            pending.graph.changes.push(change.clone());
            pending.writes.push(PlannedWrite::command(
                vec![
                    "dep".into(),
                    "remove".into(),
                    "--".into(),
                    from.to_string(),
                    to.to_string(),
                ],
                vec![change],
                WritePhase::Remove,
            ));
        } else if inside_from != inside_to {
            pending
                .graph
                .changes
                .push(crate::GraphChange::RetainExternalEdge {
                    from: from.clone(),
                    to: to.clone(),
                    kind: kind.clone(),
                });
        }
    }
}

fn plan_parent_edges(
    v: &ValidatedGraph,
    ids: &BTreeMap<StepId, BeadId>,
    missing: &BTreeSet<StepId>,
    attach: bool,
    edge_planner: &mut EdgePlanner<'_>,
) -> Result<(), BeadComposeError> {
    for step in &v.steps {
        let from = endpoint(&BeadEndpoint::Step(step.id.clone()), ids, missing, attach);
        let to = if attach && let Some(id) = anchor(v) {
            endpoint(&BeadEndpoint::Bead(id.clone()), ids, missing, attach)
        } else {
            Endpoint::Planned {
                display: GraphEndpoint::Root,
                key: PlanKey::root(),
                planned: anchor(v).map_or(PlannedEndpoint::Root, |id| {
                    PlannedEndpoint::Named(BeadEndpoint::Bead(id.clone()))
                }),
            }
        };
        edge_planner.add_edge(&from, &to, &GraphDependencyType::ParentChild)?;
    }
    Ok(())
}

/// Track an edge between two existing beads: it is declared by the plan, and
/// when absent it must be added by a separate `bd dep add`.
fn note_edge(
    from: &Endpoint,
    to: &Endpoint,
    kind: &GraphDependencyType,
    existing: bool,
    repoured: bool,
    pending: &mut PendingCreate,
    declared: &mut BTreeSet<(BeadId, BeadId)>,
) {
    if let (Endpoint::Existing { id: from, .. }, Endpoint::Existing { id: to, .. }) = (from, to) {
        if *kind != GraphDependencyType::ParentChild {
            declared.insert((from.clone(), to.clone()));
        }
        if !existing {
            let change = crate::GraphChange::AddEdge {
                from: crate::GraphEndpoint::Bead(from.clone()),
                to: crate::GraphEndpoint::Bead(to.clone()),
                kind: kind.clone(),
            };
            let changes = if repoured && *kind != GraphDependencyType::ParentChild {
                pending.graph.changes.push(change.clone());
                vec![change]
            } else {
                Vec::new()
            };
            pending.writes.push(PlannedWrite::command(
                vec![
                    "dep".into(),
                    "add".into(),
                    "--type".into(),
                    kind.to_string(),
                    "--".into(),
                    from.to_string(),
                    to.to_string(),
                ],
                changes,
                WritePhase::Add,
            ));
        }
    }
}

fn finish_edges(
    absent: Vec<crate::contract::MissingEdge>,
    edges: Vec<Value>,
) -> Result<Vec<Value>, BeadComposeError> {
    if absent.is_empty() {
        Ok(edges)
    } else {
        Err(BeadComposeError::GraphEdgeMissing { edges: absent })
    }
}

fn planned_edge_json(from: &Endpoint, to: &Endpoint, kind: &GraphDependencyType) -> Value {
    let mut edge = serde_json::Map::new();
    for (prefix, ep) in [("from", from), ("to", to)] {
        match ep {
            Endpoint::Planned { key, .. } => {
                edge.insert(format!("{prefix}_key"), json!(key.as_str()));
            }
            Endpoint::Existing { id, .. } => {
                edge.insert(format!("{prefix}_id"), json!(id));
            }
        }
    }
    edge.insert("type".into(), json!(kind.to_string()));
    Value::Object(edge)
}

type PlannedEdges = Vec<(BeadEndpoint, BeadEndpoint, GraphDependencyType)>;
type ExistingEdges = BTreeMap<(BeadId, BeadId), GraphDependencyType>;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum CycleNode {
    Bead(BeadId),
    Step(StepId),
    Root,
}

impl From<&GraphEndpoint> for CycleNode {
    fn from(endpoint: &GraphEndpoint) -> Self {
        match endpoint {
            GraphEndpoint::Bead(id) => Self::Bead(id.clone()),
            GraphEndpoint::Step(id) => Self::Step(id.clone()),
            GraphEndpoint::Root => Self::Root,
        }
    }
}

/// Validate the final plan, not an intermediate union that would falsely reject
/// an edge reversal. Nonblocking relations follow bd's cycle semantics.
fn validate_post_delta_cycles(
    pending: &PendingCreate,
    existing: &ExistingEdges,
) -> Result<(), BeadComposeError> {
    let blocking = |kind: &GraphDependencyType| {
        matches!(
            kind,
            GraphDependencyType::Known(
                BeadDependencyType::Blocks | BeadDependencyType::ConditionalBlocks
            )
        )
    };
    let removed: BTreeSet<_> = pending
        .graph
        .changes
        .iter()
        .filter_map(|change| match change {
            crate::GraphChange::RemoveInternalEdge { from, to, .. } => {
                Some((from.clone(), to.clone()))
            }
            _ => None,
        })
        .collect();
    let mut edges: BTreeMap<CycleNode, BTreeSet<CycleNode>> = BTreeMap::new();
    for ((from, to), kind) in existing {
        if blocking(kind) && !removed.contains(&(from.clone(), to.clone())) {
            edges
                .entry(CycleNode::Bead(from.clone()))
                .or_default()
                .insert(CycleNode::Bead(to.clone()));
        }
    }
    for edge in &pending.graph.edges {
        if blocking(&edge.kind) {
            edges
                .entry(CycleNode::from(&edge.from))
                .or_default()
                .insert(CycleNode::from(&edge.to));
        }
    }
    if has_cycle(&edges) {
        return Err(BeadComposeError::GraphApplyFailed {
            command: Vec::new(),
            status: None,
            cause: "graph contains a blocking dependency cycle (local plan preflight)".into(),
        });
    }
    Ok(())
}

fn has_cycle(edges: &BTreeMap<CycleNode, BTreeSet<CycleNode>>) -> bool {
    let mut incoming = BTreeMap::new();
    for (from, targets) in edges {
        incoming.entry(from.clone()).or_insert(0usize);
        for to in targets {
            *incoming.entry(to.clone()).or_insert(0) += 1;
        }
    }
    let mut ready: BTreeSet<_> = incoming
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(node, _)| node.clone())
        .collect();
    let mut visited = 0;
    while let Some(node) = ready.pop_first() {
        visited += 1;
        for to in edges.get(&node).into_iter().flatten() {
            if let Some(count) = incoming.get_mut(to) {
                *count -= 1;
                if *count == 0 {
                    ready.insert(to.clone());
                }
            }
        }
    }
    visited != incoming.len()
}

fn read_edges(
    v: &ValidatedGraph,
    ids: &BTreeMap<StepId, BeadId>,
    missing: &BTreeSet<StepId>,
    attach: bool,
    existing: Option<&Existing>,
    reader: &mut impl GraphReader,
) -> Result<(PlannedEdges, ExistingEdges), BeadComposeError> {
    let mut planned_edges = Vec::new();
    for step in &v.steps {
        for dep in &step.needs {
            planned_edges.push((
                BeadEndpoint::Step(step.id.clone()),
                BeadEndpoint::Step(dep.clone()),
                BeadDependencyType::Blocks.into(),
            ));
        }
    }
    for relation in &v.relations {
        let kind = relation.kind.into();
        planned_edges.push((relation.from.clone(), relation.to.clone(), kind));
    }
    let mut existing_edges = BTreeMap::new();
    // Include external sources: their dependency rows must also be checked.
    let mut sources = BTreeSet::new();
    for (from, _, _) in &planned_edges {
        let ep = endpoint(from, ids, missing, attach);
        if let Endpoint::Existing { id, .. } = ep {
            sources.insert(id);
        }
    }
    for step in &v.steps {
        if !missing.contains(&step.id)
            && let Some(id) = ids.get(&step.id)
        {
            sources.insert(id.clone());
        }
    }
    if let Some(existing) = existing {
        sources.extend(existing.rows.keys().cloned());
    }
    for id in sources {
        for (to, kind) in reader.dependencies(&id)? {
            existing_edges.insert((id.clone(), to), kind);
        }
        if existing.is_some() {
            for (from, kind) in reader.dependents(&id)? {
                existing_edges.insert((from, id.clone()), kind);
            }
        }
    }
    Ok((planned_edges, existing_edges))
}

fn check_edge(
    from: &Endpoint,
    to: &Endpoint,
    kind: &GraphDependencyType,
    existing: &BTreeMap<(BeadId, BeadId), GraphDependencyType>,
    absent: &mut Vec<MissingEdge>,
) -> Result<bool, BeadComposeError> {
    let (Endpoint::Existing { id: from, .. }, Endpoint::Existing { id: to, .. }) = (from, to)
    else {
        return Ok(false);
    };
    match existing.get(&(from.clone(), to.clone())) {
        Some(actual) if actual == kind => Ok(true),
        Some(actual) => Err(BeadComposeError::GraphEdgeConflict {
            from: from.clone(),
            to: to.clone(),
            existing: actual.clone(),
            requested: kind.clone(),
        }),
        None => {
            absent.push(MissingEdge {
                from: from.clone(),
                to: to.clone(),
                kind: kind.clone(),
            });
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planned_step_metadata_and_provenance_match_the_validated_definition() {
        for metadata in [
            json!({}),
            json!({"team":"compiler","nested":{"enabled":true}}),
        ] {
            let directory = tempfile::tempdir().unwrap();
            let mut request =
                crate::execute::tests::request(directory.path(), crate::BeadOperation::PreviewPour);
            request.bead_variables.clear();
            let cooked = serde_json::from_value(json!({
                "formula":"example", "type":"workflow", "steps":[{
                    "id":"build", "title":"Build", "priority":2, "metadata":metadata
                }]
            }))
            .unwrap();
            let graph = super::super::validate::validate(
                &request,
                cooked,
                b"rendered",
                BeadGraphMode::Pour,
            )
            .unwrap();
            let step = &graph.steps[0];
            let expected_definition = json!({"title":"Build","priority":2,"metadata":metadata});
            let expected_hash =
                super::super::validate::digest(&serde_json::to_vec(&expected_definition).unwrap())
                    .unwrap();
            for advanced in [false, true] {
                let (_, node) = create_step(&graph, advanced, step, None, false);
                let mut expected_metadata = metadata.as_object().unwrap().clone();
                let provenance = if advanced {
                    json!({"v":2,"mode":"pour","formula":"example","step":"build","parent":null,"ref":null,
                        "node_definition":expected_hash,"revision":graph.revision,"inputs":graph.inputs})
                } else {
                    json!({"v":1,"mode":"pour","formula":"example","step":"build","parent":null,"ref":null,
                        "revision":graph.revision,"inputs":graph.inputs})
                };
                expected_metadata.insert(PROVENANCE_KEY.into(), provenance);
                assert_eq!(
                    node,
                    json!({"key":"step:build","parent_key":"_root","title":"Build","priority":2,"metadata":expected_metadata})
                );
            }
        }
    }

    #[test]
    fn unowned_node_conflict_has_execution_error_class() {
        let step = StepId::new("build").unwrap();
        let id = BeadId::new("proj-1.rel-build").unwrap();
        let digest = crate::Sha256Digest::new(format!("sha256:{}", "a".repeat(64))).unwrap();
        let graph = ValidatedGraph {
            mode: BeadGraphMode::Attach,
            parent: Some(BeadId::new("proj-1").unwrap()),
            root: None,
            repour: true,
            reference: Some(crate::GraphRef::new("rel").unwrap()),
            formula: crate::FormulaName::new("example").unwrap(),
            description: String::new(),
            revision: digest.clone(),
            inputs: digest,
            steps: vec![Step {
                id: step.clone(),
                fields: Map::new(),
                needs: vec![],
            }],
            relations: vec![],
        };
        let error = check_ownership(
            &graph,
            true,
            &BTreeMap::from([(step, id.clone())]),
            &BTreeMap::from([(id, json!({"metadata": {}}))]),
        )
        .unwrap_err();
        assert_eq!(error.code(), "BEADS_GRAPH_CONFLICT");
        assert_eq!(error.class(), crate::BeadErrorClass::Execution);
    }

    fn graph() -> BeadGraph {
        let step = StepId::new("build").unwrap();
        BeadGraph {
            mode: BeadGraphMode::Pour,
            parent: Some(BeadId::new("proj-1").unwrap()),
            ref_: None,
            formula: crate::FormulaName::new("example").unwrap(),
            revision: crate::Sha256Digest::new(format!("sha256:{}", "a".repeat(64))).unwrap(),
            plan_path: None,
            ids: BTreeMap::from([(step, BeadId::new("proj-1.build").unwrap())]),
            nodes: Vec::new(),
            edges: Vec::new(),
            changes: Vec::new(),
        }
    }

    #[test]
    fn planned_endpoints_resolve_when_their_identity_is_available() {
        let graph = graph();
        let step = StepId::new("build").unwrap();
        let endpoint = PlannedEndpoint::Named(BeadEndpoint::Step(step));

        assert_eq!(
            endpoint.resolve(&graph),
            Some(GraphEndpoint::Bead(BeadId::new("proj-1.build").unwrap()))
        );
        assert_eq!(
            PlannedEndpoint::Root.resolve(&graph),
            graph.parent.clone().map(GraphEndpoint::Bead)
        );
        let bead = BeadId::new("proj-9").unwrap();
        assert_eq!(
            PlannedEndpoint::Named(BeadEndpoint::Bead(bead.clone())).resolve(&graph),
            Some(GraphEndpoint::Bead(bead))
        );
    }

    #[test]
    fn unresolved_planned_endpoints_return_none() {
        let mut graph = graph();
        graph.ids.clear();
        graph.parent = None;

        assert_eq!(
            PlannedEndpoint::Named(BeadEndpoint::Step(StepId::new("build").unwrap()))
                .resolve(&graph),
            None
        );
        assert_eq!(PlannedEndpoint::Root.resolve(&graph), None);
    }

    #[test]
    fn planned_endpoint_pair_is_not_treated_as_an_existing_dependency() {
        let step = StepId::new("build").unwrap();
        let from = Endpoint::Planned {
            display: GraphEndpoint::Step(step.clone()),
            key: PlanKey::step(&step, false),
            planned: PlannedEndpoint::Named(BeadEndpoint::Step(step)),
        };
        let id = BeadId::new("proj-1").unwrap();
        let to = Endpoint::Existing {
            display: GraphEndpoint::Bead(id.clone()),
            id,
        };
        let mut absent = Vec::new();

        let result = check_edge(
            &from,
            &to,
            &GraphDependencyType::Known(BeadDependencyType::Blocks),
            &BTreeMap::new(),
            &mut absent,
        );

        assert!(!result.unwrap());
        assert!(absent.is_empty());
    }
}
