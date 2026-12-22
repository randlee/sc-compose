#[cfg(test)]
mod tests {
    use serde::Serialize;
    use serde::de::DeserializeOwned;

    use crate::{
        BeadDependencyType, BeadOperation, BeadPourMode, BeadStage, GraphConflictReason,
        GraphField, GraphFormulaUnsupportedReason, GraphIdField, GraphRelationInvalidReason,
        RelationRuleInvalidReason,
    };

    fn assert_wire_names<T>(variants: &[T], as_str: fn(T) -> &'static str)
    where
        T: Copy + std::fmt::Debug + std::fmt::Display + PartialEq + Serialize + DeserializeOwned,
    {
        for variant in variants {
            let wire_name = as_str(*variant);
            let serialized = serde_json::to_value(variant).unwrap();
            assert_eq!(serialized, serde_json::Value::String(wire_name.to_owned()));
            assert_eq!(serde_json::from_value::<T>(serialized).unwrap(), *variant);
            assert_eq!(variant.to_string(), wire_name);
        }
    }

    #[test]
    fn bead_operation_wire_names_match_serde() {
        assert_wire_names(BeadOperation::ALL, BeadOperation::as_str);
    }

    #[test]
    fn bead_stage_wire_names_match_serde() {
        assert_wire_names(BeadStage::ALL, BeadStage::as_str);
    }

    #[test]
    fn bead_pour_mode_wire_names_match_serde() {
        assert_wire_names(BeadPourMode::ALL, BeadPourMode::as_str);
    }

    #[test]
    fn bead_dependency_type_wire_names_match_serde() {
        assert_wire_names(BeadDependencyType::ALL, BeadDependencyType::as_str);
    }

    #[test]
    fn graph_id_field_wire_names_match_serde() {
        assert_wire_names(GraphIdField::ALL, GraphIdField::as_str);
    }

    #[test]
    fn graph_relation_invalid_reason_wire_names_match_serde() {
        assert_wire_names(
            GraphRelationInvalidReason::ALL,
            GraphRelationInvalidReason::as_str,
        );
    }

    #[test]
    fn relation_rule_invalid_reason_wire_names_match_serde() {
        assert_wire_names(
            RelationRuleInvalidReason::ALL,
            RelationRuleInvalidReason::as_str,
        );
    }

    #[test]
    fn graph_formula_unsupported_reason_wire_names_match_serde() {
        assert_wire_names(
            GraphFormulaUnsupportedReason::ALL,
            GraphFormulaUnsupportedReason::as_str,
        );
    }

    #[test]
    fn graph_field_wire_names_match_serde() {
        assert_wire_names(GraphField::ALL, GraphField::as_str);
    }

    #[test]
    fn graph_conflict_reason_wire_names_match_serde() {
        assert_wire_names(GraphConflictReason::ALL, GraphConflictReason::as_str);
    }
}
