use std::fmt;

use serde::{Deserialize, Serialize};

/// Severity assigned to a diagnostic record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiagnosticSeverity {
    /// Fatal condition.
    Error,
    /// Non-fatal condition requiring user attention.
    Warning,
    /// Informational diagnostic.
    Info,
}

impl DiagnosticSeverity {
    /// All supported values in declaration order.
    pub const ALL: &[Self] = &[Self::Error, Self::Warning, Self::Info];
}

impl fmt::Display for DiagnosticSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
        };
        f.write_str(severity)
    }
}

/// Error class owning a diagnostic code; it fixes the CLI exit status and the
/// Python exception class. `Notice` is for warnings and informational codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorClass {
    /// Template or profile resolution.
    Resolve,
    /// Include expansion.
    Include,
    /// Input or template validation.
    Validation,
    /// Rendering or output writing.
    Render,
    /// Configuration, request or usage.
    Config,
    /// Structured extraction.
    Extract,
    /// Non-fatal warning or information.
    Notice,
}

impl ErrorClass {
    /// CLI exit status for a failure of this class (0 for `Notice`).
    #[must_use]
    pub const fn exit_status(self) -> i32 {
        match self {
            Self::Resolve | Self::Config => 3,
            Self::Include | Self::Validation | Self::Render | Self::Extract => 2,
            Self::Notice => 0,
        }
    }

    /// Python exception class name raised for this class, if any.
    #[must_use]
    pub const fn python_exception(self) -> Option<&'static str> {
        match self {
            Self::Resolve => Some("ScResolveError"),
            Self::Include => Some("ScIncludeError"),
            Self::Validation => Some("ScValidationError"),
            Self::Render => Some("ScRenderError"),
            Self::Config | Self::Extract => Some("ScConfigError"),
            Self::Notice => None,
        }
    }
}

macro_rules! diagnostic_codes {
    ($($(#[$meta:meta])* $variant:ident => $wire:literal, $class:ident,)+) => {
        /// Canonical stable diagnostic code.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum DiagnosticCode {
            $($(#[$meta])* #[serde(rename = $wire)] $variant,)+
        }

        impl DiagnosticCode {
            /// Canonical list of every stable diagnostic code.
            pub const ALL: &[Self] = &[$(Self::$variant,)+];

            /// Return the stable string representation of the code.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $wire,)+ }
            }

            /// Return the error class that owns this code.
            #[must_use]
            pub const fn class(self) -> ErrorClass {
                match self { $(Self::$variant => ErrorClass::$class,)+ }
            }
        }
    };
}

diagnostic_codes! {
    /// No matching template or profile was found.
    ErrResolveNotFound => "ERR_RESOLVE_NOT_FOUND", Resolve,
    /// The template path escapes the configured roots.
    ErrResolveEscape => "ERR_RESOLVE_ESCAPE", Resolve,
    /// Multiple matching templates or profiles were found.
    ErrResolveAmbiguous => "ERR_RESOLVE_AMBIGUOUS", Resolve,
    /// An include path escaped the configured confinement root.
    ErrIncludeEscape => "ERR_INCLUDE_ESCAPE", Include,
    /// An include target could not be resolved.
    ErrIncludeNotFound => "ERR_INCLUDE_NOT_FOUND", Include,
    /// An include target or resolved template path exists but could not be
    /// read due to filesystem permissions.
    ErrIncludePermissionDenied => "ERR_INCLUDE_PERMISSION_DENIED", Include,
    /// An include directive resolved to a directory instead of a file.
    ErrIncludeIsADirectory => "ERR_INCLUDE_IS_A_DIRECTORY", Include,
    /// An include chain traversed a filesystem symlink loop.
    ErrIncludeFilesystemLoop => "ERR_INCLUDE_FILESYSTEM_LOOP", Include,
    /// The include graph re-entered an active file, forming a cycle.
    ErrIncludeCycle => "ERR_INCLUDE_CYCLE", Include,
    /// The include graph exceeded the configured maximum depth.
    ErrIncludeDepth => "ERR_INCLUDE_DEPTH", Include,
    /// An include target could not be enumerated as a static dependency.
    ErrIncludeDynamicUnresolved => "ERR_INCLUDE_DYNAMIC_UNRESOLVED", Include,
    /// Structured object input used an unsupported shape.
    ErrValObjectShape => "ERR_VAL_OBJECT_SHAPE", Validation,
    /// Legacy code reserved for a retired nested-array validation restriction.
    ///
    /// Current recursive structured-input validation does not emit this code
    /// for JSON/YAML-compatible values, but it remains part of the public
    /// diagnostic enum for compatibility.
    ErrValNestedArrayUnsupported => "ERR_VAL_NESTED_ARRAY_UNSUPPORTED", Validation,
    /// Frontmatter declarations contained duplicate variables.
    ErrValDuplicate => "ERR_VAL_DUPLICATE", Validation,
    /// Frontmatter used both defaults sections and `input_defaults` overrides them.
    WarnValConflictingDefaultSections => "WARN_VAL_CONFLICTING_DEFAULT_SECTIONS", Notice,
    /// The first frontmatter block contained an ignored top-level key.
    WarnConfigUnknownFrontmatterKey => "WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY", Notice,
    /// `--all` was requested for a template without stacked headers.
    WarnConfigSinglePassAllFallback => "WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK", Notice,
    /// A private Beads staging directory could not be removed.
    WarnBeadsStagingCleanup => "WARN_BEADS_STAGING_CLEANUP", Notice,
    /// A configuration file could not be parsed.
    WarnConfigFileUnparsable => "WARN_CONFIG_FILE_UNPARSABLE", Notice,
    /// A configuration file could not be read.
    WarnConfigFileUnreadable => "WARN_CONFIG_FILE_UNREADABLE", Notice,
    /// A configuration key is not supported.
    WarnConfigUnknownKey => "WARN_CONFIG_UNKNOWN_KEY", Notice,
    /// A configured root is missing.
    WarnConfigRootMissing => "WARN_CONFIG_ROOT_MISSING", Notice,
    /// A configured root is not a directory.
    WarnConfigRootNotFolder => "WARN_CONFIG_ROOT_NOT_FOLDER", Notice,
    /// A configuration value is invalid.
    WarnConfigInvalidValue => "WARN_CONFIG_INVALID_VALUE", Notice,
    /// A template uses a redundant frontmatter/YAML safety filter chain.
    WarnLintRedundantFilterChain => "WARN_LINT_REDUNDANT_FILTER_CHAIN", Notice,
    /// A JSON template uses the manually quoted legacy interpolation shape.
    WarnJsonLegacyEscapeMode => "WARN_JSON_LEGACY_ESCAPE_MODE", Notice,
    /// A quoted JSON placeholder expression is too complex to classify safely.
    WarnJsonQuotedPlaceholder => "WARN_JSON_QUOTED_PLACEHOLDER", Notice,
    /// A JSON placeholder shape is incompatible with the effective mode.
    ErrJsonModeContract => "ERR_JSON_MODE_CONTRACT", Validation,
    /// An included template explicitly declares a JSON mode that conflicts
    /// with the root template's effective mode.
    ErrJsonModeIncludeConflict => "ERR_JSON_MODE_INCLUDE_CONFLICT", Validation,
    /// A template body was empty when content was required.
    ErrValEmpty => "ERR_VAL_EMPTY", Validation,
    /// The root template omitted a frontmatter block.
    ErrValMissingFrontmatter => "ERR_VAL_MISSING_FRONTMATTER", Validation,
    /// A required variable was still missing after context merge.
    ErrValMissingRequired => "ERR_VAL_MISSING_REQUIRED", Validation,
    /// A required nested field path was missing inside a present object.
    ErrValMissingNestedField => "ERR_VAL_MISSING_NESTED_FIELD", Validation,
    /// Nested required-path traversal encountered the wrong intermediate shape.
    ErrValShapeMismatch => "ERR_VAL_SHAPE_MISMATCH", Validation,
    /// A required variable consumed by a bare for-loop was not an array.
    ErrValArrayShapeMismatch => "ERR_VAL_ARRAY_SHAPE_MISMATCH", Validation,
    /// A referenced token was not declared in frontmatter.
    ErrValUndeclaredToken => "ERR_VAL_UNDECLARED_TOKEN", Validation,
    /// A caller-provided variable was not declared or referenced.
    ErrValExtraInput => "ERR_VAL_EXTRA_INPUT", Validation,
    /// A referenced variable had no value binding at render time.
    ErrValUnboundVariable => "ERR_VAL_UNBOUND_VARIABLE", Validation,
    /// A variable was not provided explicitly and a default value was used.
    InfoValDefaultUsed => "INFO_VAL_DEFAULT_USED", Notice,
    /// The CLI attempted to read stdin twice for incompatible inputs.
    ErrRenderStdinDoubleRead => "ERR_RENDER_STDIN_DOUBLE_READ", Render,
    /// Template syntax or engine evaluation failed.
    ErrRenderTemplate => "ERR_RENDER_TEMPLATE", Render,
    /// A template explicitly raised an exception.
    ErrRenderRaised => "ERR_RENDER_RAISED", Render,
    /// Output writing or materialization failed.
    ErrRenderWrite => "ERR_RENDER_WRITE", Render,
    /// JSON Lines append requires one JSON object.
    ErrRenderAppendNotObject => "ERR_RENDER_APPEND_NOT_OBJECT", Render,
    /// JSON Lines append target has an incomplete final record.
    ErrRenderAppendNoFinalNewline => "ERR_RENDER_APPEND_NO_FINAL_NEWLINE", Render,
    /// A write was refused because the target was read-only.
    ErrConfigReadonly => "ERR_CONFIG_READONLY", Config,
    /// A command or helper was invoked in an incompatible mode.
    ErrConfigMode => "ERR_CONFIG_MODE", Config,
    /// JSON escape mode was declared for a non-JSON template.
    ErrJsonEscapeModeNonJson => "ERR_JSON_ESCAPE_MODE_NON_JSON", Validation,
    /// Legacy JSON interpolation received a non-string value in a quoted slot.
    ErrJsonLegacyNonString => "ERR_JSON_LEGACY_NON_STRING", Validation,
    /// Rendered JSON failed the complete-body parser gate.
    ErrRenderJsonMalformed => "ERR_RENDER_JSON_MALFORMED", Render,
    /// Rendered JSON exceeded the supported nesting limit.
    ErrRenderJsonDepthLimit => "ERR_RENDER_JSON_DEPTH_LIMIT", Render,
    /// A configuration or text file could not be read as valid text.
    ErrConfigRead => "ERR_CONFIG_READ", Config,
    /// Configuration or YAML parsing failed.
    ErrConfigParse => "ERR_CONFIG_PARSE", Config,
    /// A var-file contained an unsupported structure.
    ErrConfigVarfile => "ERR_CONFIG_VARFILE", Config,
    /// A named example or template pack could not be found.
    ErrConfigPackNotFound => "ERR_CONFIG_PACK_NOT_FOUND", Config,
    /// A requested CLI help topic was not registered.
    ErrConfigHelpTopicNotFound => "ERR_CONFIG_HELP_TOPIC_NOT_FOUND", Config,
    /// A named template pack was not renderable by name.
    ErrConfigPackNotRenderable => "ERR_CONFIG_PACK_NOT_RENDERABLE", Config,
    /// A template import target already exists.
    ErrConfigTemplateExists => "ERR_CONFIG_TEMPLATE_EXISTS", Config,
    /// An extraction request violates the in-memory contract.
    ErrExtractInvalidRequest => "ERR_EXTRACT_INVALID_REQUEST", Config,
    /// The rendered extraction input is malformed XML.
    ErrExtractMalformed => "ERR_EXTRACT_MALFORMED", Extract,
    /// The template uses syntax outside the supported extraction subset.
    ErrExtractUnsupported => "ERR_EXTRACT_UNSUPPORTED", Extract,
    /// The extraction result has more than one structural interpretation.
    ErrExtractAmbiguous => "ERR_EXTRACT_AMBIGUOUS", Extract,
    /// A declared extraction occurrence was not observed in the rendered XML.
    WarnExtractNotObserved => "WARN_EXTRACT_NOT_OBSERVED", Notice,
    /// Extraction evidence is insufficient for a high-confidence report.
    WarnExtractLowConfidence => "WARN_EXTRACT_LOW_CONFIDENCE", Notice,
    /// Bytes were removed from an approved rendered XML preamble.
    WarnExtractDirtyPrefixStripped => "WARN_EXTRACT_DIRTY_PREFIX_STRIPPED", Notice,
    /// The rendered JSON input is malformed.
    ErrExtractJsonMalformed => "ERR_EXTRACT_JSON_MALFORMED", Extract,
    /// A JSON object contains a duplicate key.
    ErrExtractJsonDuplicateKey => "ERR_EXTRACT_JSON_DUPLICATE_KEY", Extract,
    /// A known-template JSON path is absent from the rendered value.
    ErrExtractJsonPathMissing => "ERR_EXTRACT_JSON_PATH_MISSING", Extract,
    /// A rendered JSON value differs from the known-template structure.
    ErrExtractJsonShapeMismatch => "ERR_EXTRACT_JSON_SHAPE_MISMATCH", Extract,
    /// A JSON placeholder occurs in an unsupported value shape.
    ErrExtractJsonValueUnsupported => "ERR_EXTRACT_JSON_VALUE_UNSUPPORTED", Extract,
    /// A JSON variable occurs at multiple distinct paths.
    ErrExtractJsonAmbiguous => "ERR_EXTRACT_JSON_AMBIGUOUS", Extract,
    /// A template expression is outside the supported known-template subset.
    ErrExtractTemplateUnsupported => "ERR_EXTRACT_TEMPLATE_UNSUPPORTED", Extract,
    /// Static raw text differs from the known template.
    ErrExtractRawStaticMismatch => "ERR_EXTRACT_RAW_STATIC_MISMATCH", Extract,
    /// A rendered XML element name differs from the known template.
    ErrExtractXmlElementMismatch => "ERR_EXTRACT_XML_ELEMENT_MISMATCH", Extract,
    /// A rendered XML attribute shape differs from the known template.
    ErrExtractXmlAttributeMismatch => "ERR_EXTRACT_XML_ATTRIBUTE_MISMATCH", Extract,
    /// A rendered XML child-node shape differs from the known template.
    ErrExtractXmlChildStructureMismatch => "ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH", Extract,
    /// XML structural matching encountered a static-content mismatch.
    ErrExtractXmlStaticMismatch => "ERR_EXTRACT_XML_STATIC_MISMATCH", Extract,
    /// XML control-flow syntax cannot be reversed by known-template matching.
    ErrExtractXmlControlFlowUnsupported => "ERR_EXTRACT_XML_CONTROL_FLOW_UNSUPPORTED", Extract,
    /// XML element names contain unsupported dynamic expressions.
    ErrExtractXmlDynamicElementName => "ERR_EXTRACT_XML_DYNAMIC_ELEMENT_NAME", Extract,
    /// XML namespaces are outside the supported unambiguous subset.
    ErrExtractXmlNamespaceUnsupported => "ERR_EXTRACT_XML_NAMESPACE_UNSUPPORTED", Extract,
    /// The requested extraction format is not supported by this surface.
    ErrExtractFormatUnsupported => "ERR_EXTRACT_FORMAT_UNSUPPORTED", Extract,
    /// The rendered YAML is malformed or not one valid document.
    ErrExtractYamlMalformed => "ERR_EXTRACT_YAML_MALFORMED", Extract,
    /// A YAML mapping repeats a key.
    ErrExtractYamlDuplicateKey => "ERR_EXTRACT_YAML_DUPLICATE_KEY", Extract,
    /// A YAML alias or anchor is outside the extraction contract.
    ErrExtractYamlAliasUnsupported => "ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED", Extract,
    /// More than one YAML document was supplied.
    ErrExtractYamlDocumentStream => "ERR_EXTRACT_YAML_DOCUMENT_STREAM", Extract,
    /// A known-template YAML path is absent from the rendered document.
    ErrExtractYamlPathMissing => "ERR_EXTRACT_YAML_PATH_MISSING", Extract,
    /// The rendered YAML shape differs from the known template.
    ErrExtractYamlShapeMismatch => "ERR_EXTRACT_YAML_SHAPE_MISMATCH", Extract,
    /// A YAML placeholder occurs outside a supported string scalar.
    ErrExtractYamlValueUnsupported => "ERR_EXTRACT_YAML_VALUE_UNSUPPORTED", Extract,
    /// A YAML variable occurs at multiple distinct paths.
    ErrExtractYamlAmbiguous => "ERR_EXTRACT_YAML_AMBIGUOUS", Extract,
    /// The rendered TOML input is malformed.
    ErrExtractTomlMalformed => "ERR_EXTRACT_TOML_MALFORMED", Extract,
    /// An extraction input exceeded a configured size, depth, or occurrence bound.
    ErrExtractInputLimit => "ERR_EXTRACT_INPUT_LIMIT", Extract,
    /// A TOML document or table contains a duplicate key.
    ErrExtractTomlDuplicateKey => "ERR_EXTRACT_TOML_DUPLICATE_KEY", Extract,
    /// A known-template TOML path is absent from the rendered document.
    ErrExtractTomlPathMissing => "ERR_EXTRACT_TOML_PATH_MISSING", Extract,
    /// The rendered TOML shape differs from the known template.
    ErrExtractTomlShapeMismatch => "ERR_EXTRACT_TOML_SHAPE_MISMATCH", Extract,
    /// A TOML placeholder occurs outside a supported string value.
    ErrExtractTomlValueUnsupported => "ERR_EXTRACT_TOML_VALUE_UNSUPPORTED", Extract,
    /// A TOML variable occurs at multiple distinct paths.
    ErrExtractTomlAmbiguous => "ERR_EXTRACT_TOML_AMBIGUOUS", Extract,
}

#[cfg(test)]
mod tests {
    use super::{DiagnosticCode, DiagnosticSeverity};

    #[test]
    fn severity_display_and_serde_spellings_are_stable() {
        for (severity, spelling) in [
            (DiagnosticSeverity::Error, "error"),
            (DiagnosticSeverity::Warning, "warning"),
            (DiagnosticSeverity::Info, "info"),
        ] {
            assert_eq!(severity.to_string(), spelling);
            assert_eq!(
                serde_json::to_string(&severity).unwrap(),
                format!("\"{spelling}\"")
            );
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the exhaustive compatibility table intentionally lists every stable code"
    )]
    fn every_diagnostic_code_has_a_stable_serde_and_as_str_spelling() {
        use DiagnosticCode::*;

        let codes = [
            (ErrResolveNotFound, "ERR_RESOLVE_NOT_FOUND"),
            (ErrResolveEscape, "ERR_RESOLVE_ESCAPE"),
            (ErrResolveAmbiguous, "ERR_RESOLVE_AMBIGUOUS"),
            (ErrIncludeEscape, "ERR_INCLUDE_ESCAPE"),
            (ErrIncludeNotFound, "ERR_INCLUDE_NOT_FOUND"),
            (ErrIncludePermissionDenied, "ERR_INCLUDE_PERMISSION_DENIED"),
            (ErrIncludeIsADirectory, "ERR_INCLUDE_IS_A_DIRECTORY"),
            (ErrIncludeFilesystemLoop, "ERR_INCLUDE_FILESYSTEM_LOOP"),
            (ErrIncludeCycle, "ERR_INCLUDE_CYCLE"),
            (ErrIncludeDepth, "ERR_INCLUDE_DEPTH"),
            (
                ErrIncludeDynamicUnresolved,
                "ERR_INCLUDE_DYNAMIC_UNRESOLVED",
            ),
            (ErrValObjectShape, "ERR_VAL_OBJECT_SHAPE"),
            (
                ErrValNestedArrayUnsupported,
                "ERR_VAL_NESTED_ARRAY_UNSUPPORTED",
            ),
            (ErrValDuplicate, "ERR_VAL_DUPLICATE"),
            (
                WarnValConflictingDefaultSections,
                "WARN_VAL_CONFLICTING_DEFAULT_SECTIONS",
            ),
            (
                WarnConfigUnknownFrontmatterKey,
                "WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY",
            ),
            (
                WarnConfigSinglePassAllFallback,
                "WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK",
            ),
            (WarnBeadsStagingCleanup, "WARN_BEADS_STAGING_CLEANUP"),
            (WarnConfigFileUnparsable, "WARN_CONFIG_FILE_UNPARSABLE"),
            (WarnConfigFileUnreadable, "WARN_CONFIG_FILE_UNREADABLE"),
            (WarnConfigUnknownKey, "WARN_CONFIG_UNKNOWN_KEY"),
            (WarnConfigRootMissing, "WARN_CONFIG_ROOT_MISSING"),
            (WarnConfigRootNotFolder, "WARN_CONFIG_ROOT_NOT_FOLDER"),
            (WarnConfigInvalidValue, "WARN_CONFIG_INVALID_VALUE"),
            (
                WarnLintRedundantFilterChain,
                "WARN_LINT_REDUNDANT_FILTER_CHAIN",
            ),
            (WarnJsonLegacyEscapeMode, "WARN_JSON_LEGACY_ESCAPE_MODE"),
            (WarnJsonQuotedPlaceholder, "WARN_JSON_QUOTED_PLACEHOLDER"),
            (ErrJsonModeContract, "ERR_JSON_MODE_CONTRACT"),
            (ErrJsonModeIncludeConflict, "ERR_JSON_MODE_INCLUDE_CONFLICT"),
            (ErrValEmpty, "ERR_VAL_EMPTY"),
            (ErrValMissingFrontmatter, "ERR_VAL_MISSING_FRONTMATTER"),
            (ErrValMissingRequired, "ERR_VAL_MISSING_REQUIRED"),
            (ErrValMissingNestedField, "ERR_VAL_MISSING_NESTED_FIELD"),
            (ErrValShapeMismatch, "ERR_VAL_SHAPE_MISMATCH"),
            (ErrValArrayShapeMismatch, "ERR_VAL_ARRAY_SHAPE_MISMATCH"),
            (ErrValUndeclaredToken, "ERR_VAL_UNDECLARED_TOKEN"),
            (ErrValExtraInput, "ERR_VAL_EXTRA_INPUT"),
            (ErrValUnboundVariable, "ERR_VAL_UNBOUND_VARIABLE"),
            (InfoValDefaultUsed, "INFO_VAL_DEFAULT_USED"),
            (ErrRenderStdinDoubleRead, "ERR_RENDER_STDIN_DOUBLE_READ"),
            (ErrRenderTemplate, "ERR_RENDER_TEMPLATE"),
            (ErrRenderRaised, "ERR_RENDER_RAISED"),
            (ErrRenderWrite, "ERR_RENDER_WRITE"),
            (ErrRenderAppendNotObject, "ERR_RENDER_APPEND_NOT_OBJECT"),
            (
                ErrRenderAppendNoFinalNewline,
                "ERR_RENDER_APPEND_NO_FINAL_NEWLINE",
            ),
            (ErrConfigReadonly, "ERR_CONFIG_READONLY"),
            (ErrConfigMode, "ERR_CONFIG_MODE"),
            (ErrJsonEscapeModeNonJson, "ERR_JSON_ESCAPE_MODE_NON_JSON"),
            (ErrJsonLegacyNonString, "ERR_JSON_LEGACY_NON_STRING"),
            (ErrRenderJsonMalformed, "ERR_RENDER_JSON_MALFORMED"),
            (ErrRenderJsonDepthLimit, "ERR_RENDER_JSON_DEPTH_LIMIT"),
            (ErrConfigRead, "ERR_CONFIG_READ"),
            (ErrConfigParse, "ERR_CONFIG_PARSE"),
            (ErrConfigVarfile, "ERR_CONFIG_VARFILE"),
            (ErrConfigPackNotFound, "ERR_CONFIG_PACK_NOT_FOUND"),
            (
                ErrConfigHelpTopicNotFound,
                "ERR_CONFIG_HELP_TOPIC_NOT_FOUND",
            ),
            (ErrConfigPackNotRenderable, "ERR_CONFIG_PACK_NOT_RENDERABLE"),
            (ErrConfigTemplateExists, "ERR_CONFIG_TEMPLATE_EXISTS"),
            (ErrExtractInvalidRequest, "ERR_EXTRACT_INVALID_REQUEST"),
            (ErrExtractMalformed, "ERR_EXTRACT_MALFORMED"),
            (ErrExtractUnsupported, "ERR_EXTRACT_UNSUPPORTED"),
            (ErrExtractAmbiguous, "ERR_EXTRACT_AMBIGUOUS"),
            (WarnExtractNotObserved, "WARN_EXTRACT_NOT_OBSERVED"),
            (WarnExtractLowConfidence, "WARN_EXTRACT_LOW_CONFIDENCE"),
            (
                WarnExtractDirtyPrefixStripped,
                "WARN_EXTRACT_DIRTY_PREFIX_STRIPPED",
            ),
            (ErrExtractJsonMalformed, "ERR_EXTRACT_JSON_MALFORMED"),
            (ErrExtractJsonDuplicateKey, "ERR_EXTRACT_JSON_DUPLICATE_KEY"),
            (ErrExtractJsonPathMissing, "ERR_EXTRACT_JSON_PATH_MISSING"),
            (
                ErrExtractJsonShapeMismatch,
                "ERR_EXTRACT_JSON_SHAPE_MISMATCH",
            ),
            (
                ErrExtractJsonValueUnsupported,
                "ERR_EXTRACT_JSON_VALUE_UNSUPPORTED",
            ),
            (ErrExtractJsonAmbiguous, "ERR_EXTRACT_JSON_AMBIGUOUS"),
            (
                ErrExtractTemplateUnsupported,
                "ERR_EXTRACT_TEMPLATE_UNSUPPORTED",
            ),
            (
                ErrExtractRawStaticMismatch,
                "ERR_EXTRACT_RAW_STATIC_MISMATCH",
            ),
            (
                ErrExtractXmlElementMismatch,
                "ERR_EXTRACT_XML_ELEMENT_MISMATCH",
            ),
            (
                ErrExtractXmlAttributeMismatch,
                "ERR_EXTRACT_XML_ATTRIBUTE_MISMATCH",
            ),
            (
                ErrExtractXmlChildStructureMismatch,
                "ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH",
            ),
            (
                ErrExtractXmlStaticMismatch,
                "ERR_EXTRACT_XML_STATIC_MISMATCH",
            ),
            (
                ErrExtractXmlControlFlowUnsupported,
                "ERR_EXTRACT_XML_CONTROL_FLOW_UNSUPPORTED",
            ),
            (
                ErrExtractXmlDynamicElementName,
                "ERR_EXTRACT_XML_DYNAMIC_ELEMENT_NAME",
            ),
            (
                ErrExtractXmlNamespaceUnsupported,
                "ERR_EXTRACT_XML_NAMESPACE_UNSUPPORTED",
            ),
            (
                ErrExtractFormatUnsupported,
                "ERR_EXTRACT_FORMAT_UNSUPPORTED",
            ),
            (ErrExtractYamlMalformed, "ERR_EXTRACT_YAML_MALFORMED"),
            (ErrExtractYamlDuplicateKey, "ERR_EXTRACT_YAML_DUPLICATE_KEY"),
            (
                ErrExtractYamlAliasUnsupported,
                "ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED",
            ),
            (
                ErrExtractYamlDocumentStream,
                "ERR_EXTRACT_YAML_DOCUMENT_STREAM",
            ),
            (ErrExtractYamlPathMissing, "ERR_EXTRACT_YAML_PATH_MISSING"),
            (
                ErrExtractYamlShapeMismatch,
                "ERR_EXTRACT_YAML_SHAPE_MISMATCH",
            ),
            (
                ErrExtractYamlValueUnsupported,
                "ERR_EXTRACT_YAML_VALUE_UNSUPPORTED",
            ),
            (ErrExtractYamlAmbiguous, "ERR_EXTRACT_YAML_AMBIGUOUS"),
            (ErrExtractTomlMalformed, "ERR_EXTRACT_TOML_MALFORMED"),
            (ErrExtractInputLimit, "ERR_EXTRACT_INPUT_LIMIT"),
            (ErrExtractTomlDuplicateKey, "ERR_EXTRACT_TOML_DUPLICATE_KEY"),
            (ErrExtractTomlPathMissing, "ERR_EXTRACT_TOML_PATH_MISSING"),
            (
                ErrExtractTomlShapeMismatch,
                "ERR_EXTRACT_TOML_SHAPE_MISMATCH",
            ),
            (
                ErrExtractTomlValueUnsupported,
                "ERR_EXTRACT_TOML_VALUE_UNSUPPORTED",
            ),
            (ErrExtractTomlAmbiguous, "ERR_EXTRACT_TOML_AMBIGUOUS"),
        ];

        assert_eq!(codes.len(), 96);
        assert_eq!(
            DiagnosticCode::ALL,
            codes
                .iter()
                .map(|(code, _)| *code)
                .collect::<Vec<_>>()
                .as_slice()
        );
        for (code, spelling) in codes {
            assert_eq!(code.as_str(), spelling);
            assert_eq!(
                serde_json::to_string(&code).unwrap(),
                format!("\"{spelling}\"")
            );
        }
    }
}
