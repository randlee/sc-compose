use crate::reporting::spec::{ReportSpec, SqlQuerySpec, StateMachineSpec};
use std::collections::BTreeMap;

#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct MermaidRenderError {
    message: String,
}

pub fn render_mermaid(spec: &ReportSpec) -> Result<String, MermaidRenderError> {
    match spec {
        ReportSpec::StateMachine(spec) => render_state_machine(spec),
        ReportSpec::SqlQuery(spec) => render_sql_query(spec),
    }
}

fn render_state_machine(spec: &StateMachineSpec) -> Result<String, MermaidRenderError> {
    if spec.states.is_empty() {
        return Err(MermaidRenderError {
            message: "state_machine specs must define at least one state".to_owned(),
        });
    }

    let mut seen = BTreeMap::new();
    for id in spec.states.iter().map(|state| state.id.as_str()).chain(
        spec.transitions
            .iter()
            .flat_map(|transition| [transition.from.as_str(), transition.to.as_str()]),
    ) {
        check_node_id(&mut seen, id, "state")?;
    }

    let mut lines = vec!["stateDiagram-v2".to_owned()];
    for state in &spec.states {
        if let Some(label) = &state.label {
            lines.push(format!(
                "  state \"{}\" as {}",
                escape_label(label),
                sanitize_node_id(&state.id)
            ));
        } else {
            lines.push(format!("  state {}", sanitize_node_id(&state.id)));
        }
        if state.terminal {
            lines.push(format!("  {} --> [*]", sanitize_node_id(&state.id)));
        }
    }
    for transition in &spec.transitions {
        let mut label_parts = Vec::new();
        if let Some(event) = &transition.event {
            label_parts.push(event.clone());
        }
        if let Some(guard) = &transition.guard {
            label_parts.push(format!("[{guard}]"));
        }
        if let Some(actor) = &transition.actor {
            label_parts.push(format!("actor:{actor}"));
        }
        if let Some(effect) = &transition.effect {
            label_parts.push(format!("/ {effect}"));
        }
        let label = if label_parts.is_empty() {
            String::new()
        } else {
            format!(" : {}", escape_label(&label_parts.join(" ")))
        };
        lines.push(format!(
            "  {} --> {}{}",
            sanitize_node_id(&transition.from),
            sanitize_node_id(&transition.to),
            label
        ));
    }
    Ok(lines.join("\n"))
}

fn render_sql_query(spec: &SqlQuerySpec) -> Result<String, MermaidRenderError> {
    if spec.tables_read.is_empty() && spec.tables_written.is_empty() {
        return Err(MermaidRenderError {
            message: "sql_query specs must define at least one read or write table".to_owned(),
        });
    }

    validate_sql_ids(spec)?;

    let query_id = sanitize_node_id(&spec.spec.id);
    let mut lines = vec!["flowchart TD".to_owned()];
    lines.push(format!(
        "  {query_id}[\"{}\"]",
        escape_label(&spec.spec.title)
    ));

    for table in &spec.tables_read {
        let node = sanitize_node_id(&format!("read-{table}"));
        lines.push(format!("  {node}[\"read: {}\"]", escape_label(table)));
        lines.push(format!("  {query_id} --> {node}"));
    }
    for table in &spec.tables_written {
        let node = sanitize_node_id(&format!("write-{table}"));
        lines.push(format!("  {node}[\"write: {}\"]", escape_label(table)));
        lines.push(format!("  {query_id} --> {node}"));
    }
    if !spec.filters.is_empty() {
        let node = sanitize_node_id(&format!("filters-{}", spec.spec.id));
        lines.push(format!(
            "  {node}[\"filters: {}\"]",
            escape_label(&spec.filters.join("; "))
        ));
        lines.push(format!("  {query_id} -.-> {node}"));
    }
    if !spec.ordering.is_empty() {
        let node = sanitize_node_id(&format!("ordering-{}", spec.spec.id));
        lines.push(format!(
            "  {node}[\"ordering: {}\"]",
            escape_label(&spec.ordering.join("; "))
        ));
        lines.push(format!("  {query_id} -.-> {node}"));
    }
    if !spec.transactional_assumptions.is_empty() {
        let node = sanitize_node_id(&format!("tx-{}", spec.spec.id));
        lines.push(format!(
            "  {node}[\"tx: {}\"]",
            escape_label(&spec.transactional_assumptions.join("; "))
        ));
        lines.push(format!("  {query_id} -.-> {node}"));
    }
    lines.push(format!(
        "  {}[\"cardinality: {}\"]",
        sanitize_node_id(&format!("cardinality-{}", spec.spec.id)),
        escape_label(&spec.cardinality)
    ));
    lines.push(format!(
        "  {query_id} -.-> {}",
        sanitize_node_id(&format!("cardinality-{}", spec.spec.id))
    ));
    Ok(lines.join("\n"))
}

fn validate_sql_ids(spec: &SqlQuerySpec) -> Result<(), MermaidRenderError> {
    let mut seen = BTreeMap::new();
    check_node_id(&mut seen, &spec.spec.id, "query")?;
    for table in &spec.tables_read {
        check_node_id(&mut seen, &format!("read-{table}"), "read")?;
    }
    for table in &spec.tables_written {
        check_node_id(&mut seen, &format!("write-{table}"), "write")?;
    }
    if !spec.filters.is_empty() {
        check_node_id(&mut seen, &format!("filters-{}", spec.spec.id), "filters")?;
    }
    if !spec.ordering.is_empty() {
        check_node_id(&mut seen, &format!("ordering-{}", spec.spec.id), "ordering")?;
    }
    if !spec.transactional_assumptions.is_empty() {
        check_node_id(&mut seen, &format!("tx-{}", spec.spec.id), "transaction")?;
    }
    check_node_id(
        &mut seen,
        &format!("cardinality-{}", spec.spec.id),
        "cardinality",
    )
}

fn check_node_id(
    seen: &mut BTreeMap<String, (String, &'static str)>,
    input: &str,
    role: &'static str,
) -> Result<(), MermaidRenderError> {
    let node = sanitize_node_id(input);
    if let Some((previous, previous_role)) = seen.get(&node)
        && (previous != input || *previous_role != role)
    {
        return Err(MermaidRenderError {
            message: format!("node IDs {previous:?} and {input:?} collide as {node:?}"),
        });
    }
    seen.insert(node, (input.to_owned(), role));
    Ok(())
}

fn escape_label(label: &str) -> String {
    label
        .replace('#', "#35;")
        .replace('&', "#amp;")
        .replace('"', "#quot;")
        .replace('<', "#lt;")
        .replace('>', "#gt;")
        .replace("\r\n", "<br/>")
        .replace(['\r', '\n'], "<br/>")
}

fn sanitize_node_id(input: &str) -> String {
    input
        .chars()
        .map(|ch| match ch {
            'a'..='z' | 'A'..='Z' | '0'..='9' => ch,
            _ => '_',
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::render_mermaid;
    use crate::reporting::spec::{
        ReportSpec, ReportSpecMetadata, SpecHeader, SqlQuerySpec, StateMachineSpec,
        StateMachineState,
    };

    fn spec_header(kind: &str, id: &str, title: &str) -> SpecHeader {
        SpecHeader {
            kind: kind.to_owned(),
            id: id.to_owned(),
            title: title.to_owned(),
            renderer_targets: vec!["mermaid".to_owned()],
        }
    }

    #[test]
    fn state_machine_specs_require_at_least_one_state() {
        render_mermaid(&ReportSpec::StateMachine(StateMachineSpec {
            spec: spec_header("state_machine", "state-empty", "State Empty"),
            states: Vec::new(),
            transitions: Vec::new(),
            metadata: ReportSpecMetadata::default(),
        }))
        .unwrap_err();
    }

    #[test]
    fn sql_query_specs_require_at_least_one_table() {
        render_mermaid(&ReportSpec::SqlQuery(SqlQuerySpec {
            spec: spec_header("sql_query", "sql-empty", "SQL Empty"),
            purpose: "test".to_owned(),
            tables_read: Vec::new(),
            tables_written: Vec::new(),
            filters: Vec::new(),
            ordering: Vec::new(),
            cardinality: "1 row".to_owned(),
            transactional_assumptions: Vec::new(),
            metadata: ReportSpecMetadata::default(),
        }))
        .unwrap_err();
    }

    #[test]
    fn colliding_state_ids_are_rejected() {
        let states = ["build:ok", "build/ok"]
            .into_iter()
            .map(|id| StateMachineState {
                id: id.to_owned(),
                label: None,
                terminal: false,
            })
            .collect();
        let spec = ReportSpec::StateMachine(StateMachineSpec {
            spec: spec_header("state_machine", "sample", "Sample"),
            states,
            transitions: Vec::new(),
            metadata: ReportSpecMetadata::default(),
        });
        render_mermaid(&spec).expect_err("sanitized IDs must be unique");
    }

    #[test]
    fn labels_escape_mermaid_entities_and_line_breaks() {
        let spec = ReportSpec::StateMachine(StateMachineSpec {
            spec: spec_header("state_machine", "sample", "Sample"),
            states: vec![StateMachineState {
                id: "one".into(),
                label: Some("&\"<>#\nline".into()),
                terminal: false,
            }],
            transitions: Vec::new(),
            metadata: ReportSpecMetadata::default(),
        });
        let output = render_mermaid(&spec).unwrap();
        assert!(output.contains("#amp;#quot;#lt;#gt;#35;<br/>line"));
    }

    #[test]
    fn colliding_sql_table_ids_are_rejected() {
        let spec = ReportSpec::SqlQuery(SqlQuerySpec {
            spec: spec_header("sql_query", "query", "Query"),
            purpose: "test".into(),
            tables_read: vec!["table:x".into(), "table/x".into()],
            tables_written: Vec::new(),
            filters: Vec::new(),
            ordering: Vec::new(),
            cardinality: "one".into(),
            transactional_assumptions: Vec::new(),
            metadata: ReportSpecMetadata::default(),
        });
        render_mermaid(&spec).expect_err("sanitized table IDs must be unique");
    }

    #[test]
    fn query_and_table_with_same_raw_node_name_are_rejected() {
        let spec = ReportSpec::SqlQuery(SqlQuerySpec {
            spec: spec_header("sql_query", "read-users", "Query"),
            purpose: "test".into(),
            tables_read: vec!["users".into()],
            tables_written: Vec::new(),
            filters: Vec::new(),
            ordering: Vec::new(),
            cardinality: "one".into(),
            transactional_assumptions: Vec::new(),
            metadata: ReportSpecMetadata::default(),
        });
        render_mermaid(&spec).expect_err("different node roles must not collapse");
    }
}
