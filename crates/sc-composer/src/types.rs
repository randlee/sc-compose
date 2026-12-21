//! Foundational public value, request, and result types for `sc-composer`.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::diagnostics::Diagnostic;

use crate::renderer::JsonEscapeMode;

/// Caller-provided render input value.
pub type InputValue = serde_json::Value;

/// Default pass number applied to frontmatter and pass-policy entries.
#[must_use]
pub const fn default_pass_number() -> u8 {
    1
}

/// Normalize zero to the default pass number.
#[must_use]
pub const fn normalize_pass_number(pass_number: u8) -> u8 {
    if pass_number == 0 {
        default_pass_number()
    } else {
        pass_number
    }
}

fn deserialize_pass_number<'de, D>(deserializer: D) -> Result<u8, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let pass_number = u8::deserialize(deserializer)?;
    Ok(normalize_pass_number(pass_number))
}

/// Convert a YAML value into a supported caller-provided input value.
///
/// # Errors
///
/// Returns [`sc_error::Error`] when the YAML value uses non-string
/// object keys or contains an unsupported scalar representation.
pub fn input_value_from_yaml(value: serde_yaml::Value) -> Result<InputValue, sc_error::Error> {
    match value {
        serde_yaml::Value::Null => Ok(serde_json::Value::Null),
        serde_yaml::Value::Bool(value) => Ok(serde_json::Value::Bool(value)),
        serde_yaml::Value::Number(value) => {
            match serde_json::from_str::<serde_json::Value>(&value.to_string()) {
                Ok(serde_json::Value::Number(number)) => Ok(serde_json::Value::Number(number)),
                _ => Err(sc_error::Error::from_code(
                    crate::codes::ERR_VAL_OBJECT_SHAPE,
                    "expected a JSON-compatible number",
                )),
            }
        }
        serde_yaml::Value::String(value) => Ok(serde_json::Value::String(value)),
        serde_yaml::Value::Sequence(values) => values
            .into_iter()
            .map(input_value_from_yaml)
            .collect::<Result<Vec<_>, _>>()
            .map(serde_json::Value::Array),
        serde_yaml::Value::Tagged(tagged) => input_value_from_yaml(tagged.value),
        serde_yaml::Value::Mapping(mapping) => mapping
            .into_iter()
            .map(|(key, value)| {
                let serde_yaml::Value::String(key) = key else {
                    return Err(sc_error::Error::from_code(
                        crate::codes::ERR_VAL_OBJECT_SHAPE,
                        "expected object/map keys to be strings",
                    ));
                };
                let value = input_value_from_yaml(value)?;
                Ok((key, value))
            })
            .collect::<Result<serde_json::Map<String, serde_json::Value>, _>>()
            .map(serde_json::Value::Object),
    }
}

/// Arbitrary metadata value used only for descriptive frontmatter fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MetadataValue(serde_yaml::Value);

impl MetadataValue {
    /// Create a metadata value from an internal YAML representation.
    pub(crate) fn new(value: serde_yaml::Value) -> Self {
        Self(value)
    }
}

impl From<serde_json::Value> for MetadataValue {
    fn from(value: serde_json::Value) -> Self {
        Self(
            serde_yaml::to_value(value)
                .expect("serde_json Number without arbitrary_precision is u64, i64 or f64"),
        )
    }
}

/// Character rule shared by variable names and discovery candidates.
pub(crate) const fn is_variable_name_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.')
}

/// Validated variable identifier used in the public API.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VariableName(String);

impl VariableName {
    /// Create a validated variable name.
    ///
    /// # Errors
    ///
    /// Returns [`sc_error::Error`] when the name is empty or contains
    /// characters outside the supported identifier set.
    pub fn new(name: impl Into<String>) -> Result<Self, sc_error::Error> {
        Self::for_argument("variable name", name)
    }

    /// Validate a variable name while retaining the caller's argument name.
    ///
    /// # Errors
    /// Returns [`sc_error::standard::ERR_ARGUMENT`] for an invalid variable name.
    pub fn for_argument(argument: &str, name: impl Into<String>) -> Result<Self, sc_error::Error> {
        let name = name.into();
        let is_valid = !name.is_empty() && name.chars().all(is_variable_name_char);

        if is_valid {
            Ok(Self(name))
        } else {
            Err(sc_error::Error::argument(
                argument,
                "a non-empty name containing only ASCII letters, digits, '.', '_' or '-'",
                name,
            ))
        }
    }

    /// Borrow the validated variable name as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VariableName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for VariableName {
    type Error = sc_error::Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&str> for VariableName {
    type Error = sc_error::Error;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

/// Non-negative include depth bound.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct IncludeDepth(u16);

impl IncludeDepth {
    /// Create a bounded include depth value.
    #[must_use]
    pub const fn new(depth: u16) -> Self {
        Self(depth)
    }

    /// Return the underlying numeric depth bound.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

/// Canonicalized root path used for confinement checks.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ConfiningRoot(PathBuf);

impl ConfiningRoot {
    /// Canonicalize and validate a confinement root.
    ///
    /// # Errors
    ///
    /// Returns [`sc_error::standard::ERR_IO`] when the path cannot be canonicalized.
    pub fn new(path: impl AsRef<Path>) -> Result<Self, sc_error::Error> {
        let path = path.as_ref();
        std::fs::canonicalize(path)
            .map(Self::from_path_buf)
            .map_err(|source| sc_error::Error::io(path, source))
    }

    /// Create a confinement root from an already-canonical path.
    #[must_use]
    pub fn from_path_buf(path: PathBuf) -> Self {
        Self(path)
    }

    /// Borrow the confinement root as a path.
    #[must_use]
    pub fn as_path(&self) -> &Path {
        &self.0
    }
}

crate::wire_enum! {
    /// Runtime family used for profile resolution policy.
    pub enum RuntimeKind {
        /// Claude runtime layout.
        Claude = "claude",
        /// Hermes runtime layout.
        Hermes = "hermes",
        /// Codex runtime layout.
        Codex = "codex",
        /// Gemini runtime layout.
        Gemini = "gemini",
        /// `OpenCode` runtime layout.
        Opencode = "opencode",
    }
}

crate::wire_enum! {
    /// Logical profile kind resolved by shared or runtime-specific prompt lookup.
    pub enum ProfileKind {
        /// Agent prompt profile.
        Agent = "agent",
        /// Command prompt profile.
        Command = "command",
        /// Skill prompt profile.
        Skill = "skill",
    }
}

/// Validated profile identifier used by profile-mode resolution.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProfileName(String);

impl ProfileName {
    /// Create a validated profile name.
    ///
    /// # Errors
    ///
    /// Returns [`sc_error::Error`] when the name is empty or contains
    /// path separators.
    pub fn new(name: impl Into<String>) -> Result<Self, sc_error::Error> {
        let name = name.into();
        if name.is_empty() || name.contains('/') || name.contains('\\') {
            Err(sc_error::Error::argument(
                "profile name",
                "a non-empty name without path separators",
                name,
            ))
        } else {
            Ok(Self(name))
        }
    }

    /// Borrow the validated profile name as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProfileName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ProfileName {
    type Error = sc_error::Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&str> for ProfileName {
    type Error = sc_error::Error;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}
/// Variant-specific composition mode.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComposeMode {
    /// Profile-mode composition by kind and profile name.
    Profile {
        /// The logical profile kind being resolved.
        kind: ProfileKind,
        /// The profile name to resolve.
        name: ProfileName,
    },
    /// File-mode composition from an explicit template path.
    File {
        /// Path to the template file to compose.
        template_path: PathBuf,
    },
}

crate::wire_enum! {
    /// Policy values used for variable diagnostics.
    #[derive(Default)]
    pub enum UnknownVariablePolicy {
        /// Treat extra variables as a hard error.
        Error = "error",
        /// Emit warnings for extra variables.
        Warn = "warn",
        /// Ignore extra variables.
        #[default]
        Ignore = "ignore",
    }
}

/// Diagnostic provenance attached to a canonical confinement path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootLabel {
    /// Configured root name.
    pub name: String,
    /// User-facing spelling of the canonical path.
    pub display_path: PathBuf,
    /// Configuration layer that supplied the root.
    pub source: String,
}

/// A configured root omitted from the effective confinement policy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedRoot {
    /// Configuration key naming the omitted root.
    pub name: String,
    /// Explanation supplied by the configuration loader.
    pub reason: String,
}

impl SkippedRoot {
    pub(crate) fn fields(roots: &[Self]) -> sc_error::Field {
        sc_error::Field::List(
            roots
                .iter()
                .map(|root| {
                    sc_error::Field::Object(vec![
                        ("name".into(), root.name.clone().into()),
                        ("reason".into(), root.reason.clone().into()),
                    ])
                })
                .collect(),
        )
    }
}

/// Data-driven resolver policy carried through request types.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolverPolicy {
    /// Ordered candidate directories used for resolution.
    pub candidate_directories: Vec<PathBuf>,
    /// Ordered filename probes used within each candidate directory.
    pub filename_probes: Vec<String>,
    /// Configured roots skipped while loading the policy.
    #[serde(default)]
    pub skipped_roots: Vec<SkippedRoot>,
    /// Diagnostic-only provenance keyed by canonical root path.
    #[serde(skip)]
    pub root_labels: BTreeMap<PathBuf, RootLabel>,
}

impl ResolverPolicy {
    pub(crate) fn with_root_details(
        &self,
        mut error: sc_error::Error,
        root: &Path,
        allowed: &[ConfiningRoot],
    ) -> sc_error::Error {
        error = error.with_field("allowed_roots", self.allowed_root_fields(root, allowed));
        if !self.skipped_roots.is_empty() {
            error = error.with_field("skipped_roots", SkippedRoot::fields(&self.skipped_roots));
        }
        error
    }

    fn allowed_root_fields(&self, root: &Path, allowed: &[ConfiningRoot]) -> sc_error::Field {
        let mut seen = std::collections::BTreeSet::new();
        sc_error::Field::List(
            std::iter::once(root)
                .chain(allowed.iter().map(ConfiningRoot::as_path))
                .filter(|path| seen.insert(*path))
                .map(|path| {
                    let enforced = path == root;
                    let (name, display, source) = self.root_labels.get(path).map_or(
                        (
                            enforced.then_some("root"),
                            path,
                            enforced.then_some("enforced root"),
                        ),
                        |label| {
                            (
                                Some(label.name.as_str()),
                                label.display_path.as_path(),
                                Some(label.source.as_str()),
                            )
                        },
                    );
                    sc_error::Field::Object(vec![
                        ("name".into(), name.into()),
                        ("path".into(), display.into()),
                        ("source".into(), source.into()),
                    ])
                })
                .collect(),
        )
    }
}

/// Parse a declared enum wire name and retain the allowed values on failure.
///
/// # Errors
/// Returns [`sc_error::standard::ERR_ARGUMENT`] for an unsupported wire name.
pub fn parse_enum<T: serde::de::DeserializeOwned + fmt::Display>(
    name: &str,
    value: &str,
    allowed: &[T],
) -> Result<T, sc_error::Error> {
    T::deserialize(serde::de::value::StrDeserializer::new(value)).map_err(
        |_error: serde::de::value::Error| {
            // Serde repeats the supplied value and allowed variants.
            let names = allowed.iter().map(ToString::to_string).collect::<Vec<_>>();
            sc_error::Error::argument(name, format!("one of {}", names.join(", ")), value)
                .with_field("allowed", names)
        },
    )
}

/// Per-pass configuration carried through the multi-pass composition pipeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PassConfig {
    /// The pass number this configuration applies to.
    #[serde(
        default = "default_pass_number",
        deserialize_with = "deserialize_pass_number"
    )]
    pub pass_number: u8,
    /// Variables declared for this pass. Carried and serialized only: the
    /// composition pipeline does not enforce them (unchanged since v1.9.0).
    /// Required variables are enforced from template frontmatter
    /// (`required_variables`, or `variables` entries with `required: true`).
    pub required_variables: Vec<VariableName>,
    /// Default values injected for this pass.
    pub defaults: BTreeMap<VariableName, InputValue>,
    /// Descriptive metadata associated with this pass.
    #[serde(default)]
    pub metadata: BTreeMap<String, MetadataValue>,
}

impl Default for PassConfig {
    fn default() -> Self {
        Self {
            pass_number: default_pass_number(),
            required_variables: Vec::new(),
            defaults: BTreeMap::new(),
            metadata: BTreeMap::new(),
        }
    }
}

/// Opt-in contract for rendering every root frontmatter pass.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MultiPassPolicy(pub Vec<(Option<u32>, PassConfig)>);

/// Policy bundle for the composition pipeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComposePolicy {
    /// Whether undeclared referenced variables are fatal.
    pub strict_undeclared_variables: bool,
    /// How to handle caller-provided variables that are not declared or used.
    pub unknown_variable_policy: UnknownVariablePolicy,
    /// How to handle referenced variables with no value at render time.
    ///
    /// `None` preserves compatibility with callers that only set
    /// `unknown_variable_policy`: the effective unbound-variable policy then
    /// inherits that value. Set this explicitly when the two diagnostic axes
    /// need different behavior.
    #[serde(default)]
    pub unbound_variable_policy: Option<UnknownVariablePolicy>,
    /// Maximum include depth allowed by the pipeline.
    pub max_include_depth: IncludeDepth,
    /// Allowed confinement roots for file access.
    pub allowed_roots: Vec<ConfiningRoot>,
    /// Resolver configuration carried into later sprints.
    pub resolver_policy: ResolverPolicy,
    /// Per-pass policy extensions for multi-pass templates.
    pub passes: Vec<PassConfig>,
    /// Optional CLI-level JSON mode override. A root frontmatter declaration
    /// takes precedence when this is `None`, followed by `Auto`.
    #[serde(default)]
    pub json_escape_mode: Option<JsonEscapeMode>,
}

impl Default for ComposePolicy {
    fn default() -> Self {
        Self {
            strict_undeclared_variables: false,
            unknown_variable_policy: UnknownVariablePolicy::Ignore,
            unbound_variable_policy: None,
            max_include_depth: IncludeDepth::new(32),
            allowed_roots: Vec::new(),
            resolver_policy: ResolverPolicy::default(),
            passes: Vec::new(),
            json_escape_mode: None,
        }
    }
}

/// Top-level library request for compose and validate entry points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComposeRequest {
    /// Optional runtime used for profile resolution policy.
    pub runtime: Option<RuntimeKind>,
    /// Variant-specific composition mode.
    pub mode: ComposeMode,
    /// Confinement root for template resolution and include checks.
    pub root: ConfiningRoot,
    /// Explicit caller-provided variables.
    pub vars_input: BTreeMap<VariableName, InputValue>,
    /// Environment-derived variables.
    pub vars_env: BTreeMap<VariableName, InputValue>,
    /// Pack-level default variables supplied by the CLI layer.
    pub vars_defaults: BTreeMap<VariableName, InputValue>,
    /// Optional guidance block appended by higher-level callers.
    pub guidance_block: Option<String>,
    /// Optional user prompt block appended by higher-level callers.
    pub user_prompt: Option<String>,
    /// Validation and resolution policy bundle.
    pub policy: ComposePolicy,
}

impl ComposeRequest {
    /// Create a file request with empty caller inputs and output additions.
    #[must_use]
    pub fn file(template_path: PathBuf, root: ConfiningRoot, policy: ComposePolicy) -> Self {
        Self {
            runtime: None,
            mode: ComposeMode::File { template_path },
            root,
            vars_input: BTreeMap::new(),
            vars_env: BTreeMap::new(),
            vars_defaults: BTreeMap::new(),
            guidance_block: None,
            user_prompt: None,
            policy,
        }
    }
}

/// Source trace for a resolved variable value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VariableSource {
    /// Explicit caller-supplied input.
    ExplicitInput,
    /// Environment-derived input.
    Environment,
    /// Built-in render-context variable injected by the runtime.
    Builtin,
    /// Default supplied by a user template pack.
    TemplateInputDefault,
    /// Default declared in the root document frontmatter.
    FrontmatterDefault,
    /// Default declared in an included document frontmatter.
    IncludedDefault,
}

impl VariableSource {
    /// All supported values in declaration order.
    pub const ALL: &[Self] = &[
        Self::ExplicitInput,
        Self::Environment,
        Self::Builtin,
        Self::TemplateInputDefault,
        Self::FrontmatterDefault,
        Self::IncludedDefault,
    ];
}

/// Resolve trace returned from profile or file resolution.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolveResult {
    /// The final resolved template path.
    pub resolved_path: PathBuf,
    /// All attempted candidate paths.
    pub attempted_paths: Vec<PathBuf>,
    /// Ambiguity candidates collected during resolution.
    pub ambiguity_candidates: Vec<PathBuf>,
}

/// Final successful composition result.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ComposeResult {
    /// Final rendered text output.
    pub rendered_text: String,
    /// Pass whose intermediate output first failed the checked-render format,
    /// when composition used a multi-pass template with a checkable format.
    #[serde(skip)]
    pub failing_pass: Option<u8>,
    /// Files resolved during composition.
    pub resolved_files: Vec<PathBuf>,
    /// Detailed resolve trace.
    pub resolve_result: ResolveResult,
    /// Provenance for resolved variable values.
    pub variable_sources: BTreeMap<VariableName, VariableSource>,
    /// Non-fatal diagnostics emitted during composition.
    pub warnings: Vec<Diagnostic>,
    /// Source-composition identity and manifest, when file composition was used.
    #[serde(skip)]
    pub composition_fingerprint: Option<crate::CompositionFingerprint>,
}

/// Structured validation result without rendered output.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ValidationReport {
    /// Whether the validation phase completed without errors.
    pub ok: bool,
    /// Non-fatal diagnostics emitted during validation.
    pub warnings: Vec<Diagnostic>,
    /// Fatal diagnostics emitted during validation.
    pub errors: Vec<Diagnostic>,
    /// Detailed resolve trace.
    pub resolve_result: ResolveResult,
}

/// Result returned by the future `frontmatter-init` helper.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrontmatterInitResult {
    /// Target file to rewrite or materialize.
    pub target_path: PathBuf,
    /// Frontmatter text that would be written.
    pub frontmatter_text: String,
    /// Full template text that would be written.
    pub template_text: String,
    /// Variables discovered during analysis.
    pub discovered_variables: Vec<VariableName>,
    /// Whether the target file changed on disk.
    pub changed: bool,
    /// Whether the operation would rewrite the target if allowed to write.
    pub would_change: bool,
}

/// Result returned by template drift verification.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VerifyResult {
    /// Whether the rendered template matches the deployed file exactly.
    pub clean: bool,
    /// Final resolved template path used for rendering.
    pub resolved_template_path: PathBuf,
    /// Deployed file compared against the rendered template output.
    pub deployed_path: PathBuf,
    /// Rendered template output used for comparison.
    pub rendered_text: String,
    /// Concrete deployed file contents.
    pub deployed_text: String,
    /// Unified diff when drift is detected.
    pub diff: Option<String>,
    /// Non-fatal diagnostics emitted while rendering the template.
    pub warnings: Vec<Diagnostic>,
}

/// Result returned by the future `init` helper.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InitResult {
    /// Path to the prompts directory.
    pub prompts_dir: PathBuf,
    /// Whether `.gitignore` was updated.
    pub gitignore_updated: bool,
    /// Relative paths created or updated during initialization.
    #[serde(default)]
    pub created: Vec<String>,
    /// Templates scanned during initialization.
    pub scanned_templates: Vec<PathBuf>,
    /// Recommendations emitted during scanning.
    pub recommendations: Vec<Diagnostic>,
    /// Whether scanned templates passed validation.
    pub validation_passed: bool,
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use serde_yaml::from_str;

    use super::{
        InputValue, PassConfig, ProfileKind, ProfileName, RuntimeKind, UnknownVariablePolicy,
        VariableName, default_pass_number, input_value_from_yaml,
    };

    #[test]
    fn init_result_deserializes_legacy_data_without_created() {
        let value = json!({
            "prompts_dir": ".prompts",
            "gitignore_updated": false,
            "scanned_templates": [],
            "recommendations": [],
            "validation_passed": true
        });
        let result: super::InitResult = serde_json::from_value(value).unwrap();
        assert!(result.created.is_empty());
    }

    #[test]
    fn runtime_kind_hermes_serializes_in_lowercase() {
        assert_eq!(
            serde_json::to_string(&RuntimeKind::Hermes).unwrap(),
            "\"hermes\""
        );
        wire_names_round_trip(
            RuntimeKind::ALL,
            &["claude", "hermes", "codex", "gemini", "opencode"],
        );
        wire_names_round_trip(ProfileKind::ALL, &["agent", "command", "skill"]);
        wire_names_round_trip(UnknownVariablePolicy::ALL, &["error", "warn", "ignore"]);
        assert_eq!(
            UnknownVariablePolicy::default(),
            UnknownVariablePolicy::Ignore
        );
    }

    /// The v1.9.0 serde spelling, `as_str` and `Display` agree and round-trip for every variant.
    fn wire_names_round_trip<T>(all: &[T], expected: &[&str])
    where
        T: Copy
            + PartialEq
            + std::fmt::Debug
            + std::fmt::Display
            + serde::Serialize
            + serde::de::DeserializeOwned,
    {
        assert_eq!(all.len(), expected.len());
        for (value, wire) in all.iter().zip(expected) {
            let json = serde_json::to_string(value).unwrap();
            assert_eq!(json, format!("\"{wire}\""));
            assert_eq!(value.to_string(), *wire);
            assert_eq!(serde_json::from_str::<T>(&json).unwrap(), *value);
        }
    }

    #[test]
    fn variable_name_rule_is_the_one_char_predicate() {
        for byte in 0u8..128 {
            let character = char::from(byte);
            assert_eq!(
                VariableName::new(character.to_string()).is_ok(),
                super::is_variable_name_char(character),
                "{byte}"
            );
        }
        assert!(!super::is_variable_name_char('é'));
        assert!(!super::is_variable_name_char('雪'));
    }

    #[test]
    fn variable_name_round_trips_for_valid_identifier() {
        let variable = VariableName::new("profile.name_1").unwrap();
        assert_eq!(variable.as_str(), "profile.name_1");
        assert_eq!(variable.to_string(), "profile.name_1");
    }

    #[test]
    fn variable_name_rejects_empty_string() {
        let error = VariableName::new("").unwrap_err();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap()["details"]["argument"]
                ["given"],
            ""
        );
    }

    #[test]
    fn variable_name_rejects_invalid_characters() {
        let error = VariableName::new("bad name!").unwrap_err();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap()["details"]["argument"]
                ["given"],
            "bad name!"
        );
    }

    #[test]
    fn variable_name_display_matches_inner_string() {
        let variable = VariableName::new("agent.name").unwrap();
        assert_eq!(format!("{variable}"), "agent.name");
    }

    #[test]
    fn input_value_from_yaml_mapping_becomes_object() {
        let yaml = from_str::<serde_yaml::Value>(
            "pr:\n  number: 43\n  url: https://example.test/pr/43\n  labels:\n    - bug\n    - release\n",
        )
        .unwrap();

        let value = input_value_from_yaml(yaml).unwrap();
        let encoded = serde_json::to_string(&value).unwrap();
        assert_eq!(serde_json::from_str::<InputValue>(&encoded).unwrap(), value);

        assert_eq!(
            value,
            json!({
                "pr": {
                    "number": 43,
                    "url": "https://example.test/pr/43",
                    "labels": ["bug", "release"]
                }
            })
        );
    }

    #[test]
    fn input_value_from_yaml_sequence_of_objects_becomes_array() {
        let yaml = from_str::<serde_yaml::Value>(
            "- id: S1\n  stage: qa\n  pr:\n    number: 43\n- id: S2\n  stage: merged\n  pr:\n    number: 44\n",
        )
        .unwrap();

        let value = input_value_from_yaml(yaml).unwrap();
        let encoded = serde_json::to_string(&value).unwrap();
        assert_eq!(serde_json::from_str::<InputValue>(&encoded).unwrap(), value);

        assert_eq!(
            value,
            json!([
                { "id": "S1", "stage": "qa", "pr": { "number": 43 } },
                { "id": "S2", "stage": "merged", "pr": { "number": 44 } }
            ])
        );
    }

    #[test]
    fn input_value_from_yaml_accepts_recursive_arrays_and_objects() {
        let yaml = from_str::<serde_yaml::Value>(
            "categories:\n  - name: Added\n    items:\n      - summary: new feature\n        prs: [588, 589]\nrows:\n  - [1, 2, 3]\n  - [4, 5]\n",
        )
        .unwrap();

        let value = input_value_from_yaml(yaml).unwrap();
        let encoded = serde_json::to_string(&value).unwrap();
        assert_eq!(serde_json::from_str::<InputValue>(&encoded).unwrap(), value);

        assert_eq!(
            value,
            json!({
                "categories": [{
                    "name": "Added",
                    "items": [{"summary": "new feature", "prs": [588, 589]}]
                }],
                "rows": [[1, 2, 3], [4, 5]]
            })
        );
    }

    #[test]
    fn input_value_from_yaml_rejects_non_string_map_keys() {
        let yaml = from_str::<serde_yaml::Value>("1: invalid-key\n").unwrap();

        let error = input_value_from_yaml(yaml).unwrap_err();

        assert_eq!(error.code(), crate::codes::ERR_VAL_OBJECT_SHAPE);
    }

    #[test]
    fn profile_name_round_trips_for_valid_identifier() {
        let profile = ProfileName::new("agent-name").unwrap();
        assert_eq!(profile.as_str(), "agent-name");
        assert_eq!(profile.to_string(), "agent-name");
    }

    #[test]
    fn profile_name_rejects_empty_string() {
        let error = ProfileName::new("").unwrap_err();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap()["details"]["argument"]
                ["given"],
            ""
        );
    }

    #[test]
    fn profile_name_rejects_path_separators() {
        let error = ProfileName::new("agent/name").unwrap_err();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap()["details"]["argument"]
                ["given"],
            "agent/name"
        );
    }

    #[test]
    fn pass_config_default_pass_number_matches_frontmatter_default() {
        assert_eq!(PassConfig::default().pass_number, default_pass_number());
    }

    #[test]
    fn pass_config_explicit_zero_normalizes_to_default_pass_number() {
        let pass_config = serde_yaml::from_str::<PassConfig>(
            "pass_number: 0\nrequired_variables: []\ndefaults: {}\n",
        )
        .unwrap();

        assert_eq!(pass_config.pass_number, default_pass_number());
        assert_eq!(super::normalize_pass_number(0), 1);
        assert_eq!(super::normalize_pass_number(1), 1);
        assert_eq!(super::normalize_pass_number(u8::MAX), u8::MAX);
    }
}
