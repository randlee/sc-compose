use crate::messages::STATE_AS;
use crate::reporting::spec::{ReportSpec, SqlQuerySpec, StateMachineSpec};
use std::collections::BTreeMap;

pub fn render_mermaid(spec: &ReportSpec) -> Result<String, crate::ReportsError> {
    match spec {
        ReportSpec::StateMachine(spec) => render_state_machine(spec),
        ReportSpec::SqlQuery(spec) => render_sql_query(spec),
    }
}

fn render_state_machine(spec: &StateMachineSpec) -> Result<String, crate::ReportsError> {
    if spec.states.is_empty() {
        return Err(sc_error::Error::argument(
            "spec",
            "a state machine with states",
            spec.states.len(),
        ));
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
            lines.push(sc_error::fill(
                STATE_AS,
                &[&escape_label(label), &sanitize_node_id(&state.id)],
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

fn render_sql_query(spec: &SqlQuerySpec) -> Result<String, crate::ReportsError> {
    if spec.query.tables_read.is_empty() && spec.query.tables_written.is_empty() {
        return Err(sc_error::Error::argument(
            "spec",
            "a query with tables",
            "no read or write tables",
        ));
    }

    let mut seen = BTreeMap::new();
    let query_id = check_node_id(&mut seen, &spec.spec.id, "query")?;
    let mut lines = vec!["flowchart TD".to_owned()];
    lines.push(format!(
        "  {query_id}[\"{}\"]",
        escape_label(&spec.spec.title)
    ));

    for (role, tables) in [
        ("read", &spec.query.tables_read),
        ("write", &spec.query.tables_written),
    ] {
        for table in tables {
            let node = check_node_id(&mut seen, &format!("{role}-{table}"), role)?;
            lines.push(format!("  {node}[\"{role}: {}\"]", escape_label(table)));
            lines.push(format!("  {query_id} --> {node}"));
        }
    }
    for (role, items) in [
        ("filters", &spec.query.filters),
        ("ordering", &spec.query.ordering),
        ("tx", &spec.query.transactional_assumptions),
    ] {
        if !items.is_empty() {
            let node = check_node_id(
                &mut seen,
                &format!("{role}-{}", spec.spec.id),
                if role == "tx" { "transaction" } else { role },
            )?;
            lines.push(format!(
                "  {node}[\"{role}: {}\"]",
                escape_label(&items.join("; "))
            ));
            lines.push(format!("  {query_id} -.-> {node}"));
        }
    }
    let cardinality = check_node_id(
        &mut seen,
        &format!("cardinality-{}", spec.spec.id),
        "cardinality",
    )?;
    lines.push(format!(
        "  {cardinality}[\"cardinality: {}\"]",
        escape_label(&spec.query.cardinality)
    ));
    lines.push(format!("  {query_id} -.-> {cardinality}"));
    Ok(lines.join("\n"))
}

fn check_node_id(
    seen: &mut BTreeMap<String, (String, &'static str)>,
    input: &str,
    role: &'static str,
) -> Result<String, crate::ReportsError> {
    let node = sanitize_node_id(input);
    if let Some((previous, previous_role)) = seen.get(&node)
        && (previous != input || *previous_role != role)
    {
        return Err(sc_error::Error::argument(
            "spec",
            "distinct node ids",
            format!("{previous:?} and {input:?}"),
        )
        .with_message(format!(
            "node IDs {previous:?} and {input:?} collide as {node:?}"
        )));
    }
    seen.insert(node.clone(), (input.to_owned(), role));
    Ok(node)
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
    crate::path_utils::slug(input, '_')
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
            query: crate::reporting::spec::SqlQueryFields {
                purpose: "test".to_owned(),
                tables_read: Vec::new(),
                tables_written: Vec::new(),
                filters: Vec::new(),
                ordering: Vec::new(),
                cardinality: "1 row".to_owned(),
                transactional_assumptions: Vec::new(),
            },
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
            query: crate::reporting::spec::SqlQueryFields {
                purpose: "test".into(),
                tables_read: vec!["table:x".into(), "table/x".into()],
                tables_written: Vec::new(),
                filters: Vec::new(),
                ordering: Vec::new(),
                cardinality: "one".into(),
                transactional_assumptions: Vec::new(),
            },
            metadata: ReportSpecMetadata::default(),
        });
        render_mermaid(&spec).expect_err("sanitized table IDs must be unique");
    }

    #[test]
    fn query_and_table_with_same_raw_node_name_are_rejected() {
        let spec = ReportSpec::SqlQuery(SqlQuerySpec {
            spec: spec_header("sql_query", "read-users", "Query"),
            query: crate::reporting::spec::SqlQueryFields {
                purpose: "test".into(),
                tables_read: vec!["users".into()],
                tables_written: Vec::new(),
                filters: Vec::new(),
                ordering: Vec::new(),
                cardinality: "one".into(),
                transactional_assumptions: Vec::new(),
            },
            metadata: ReportSpecMetadata::default(),
        });
        render_mermaid(&spec).expect_err("different node roles must not collapse");
    }
}
