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

// Keep the enum, iteration surface and stable spellings in one declaration.
macro_rules! diagnostic_codes {
    ($( $(#[$attribute:meta])* $variant:ident => $spelling:literal, )*) => {
        /// Canonical stable diagnostic code.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum DiagnosticCode {
            $( $(#[$attribute])* #[serde(rename = $spelling)] $variant, )*
        }

        impl DiagnosticCode {
            /// Every canonical diagnostic code, in declaration order.
            pub const ALL: &[Self] = &[$(Self::$variant,)*];

            /// Return the stable string representation of the code.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $spelling,)* }
            }
        }
    };
}

diagnostic_codes! {
    /// No matching template or profile was found.
    ErrResolveNotFound => "ERR_RESOLVE_NOT_FOUND",
    /// The template path escapes the configured roots.
    ErrResolveEscape => "ERR_RESOLVE_ESCAPE",
    /// Multiple matching templates or profiles were found.
    ErrResolveAmbiguous => "ERR_RESOLVE_AMBIGUOUS",
    /// An include path escaped the configured confinement root.
    ErrIncludeEscape => "ERR_INCLUDE_ESCAPE",
    /// An include target could not be resolved.
    ErrIncludeNotFound => "ERR_INCLUDE_NOT_FOUND",
    /// An include target or resolved template path exists but could not be
    /// read due to filesystem permissions.
    ErrIncludePermissionDenied => "ERR_INCLUDE_PERMISSION_DENIED",
    /// An include directive resolved to a directory instead of a file.
    ErrIncludeIsADirectory => "ERR_INCLUDE_IS_A_DIRECTORY",
    /// An include chain traversed a filesystem symlink loop.
    ErrIncludeFilesystemLoop => "ERR_INCLUDE_FILESYSTEM_LOOP",
    /// The include graph re-entered an active file, forming a cycle.
    ErrIncludeCycle => "ERR_INCLUDE_CYCLE",
    /// The include graph exceeded the configured maximum depth.
    ErrIncludeDepth => "ERR_INCLUDE_DEPTH",
    /// An include target could not be enumerated as a static dependency.
    ErrIncludeDynamicUnresolved => "ERR_INCLUDE_DYNAMIC_UNRESOLVED",
    /// Structured object input used an unsupported shape.
    ErrValObjectShape => "ERR_VAL_OBJECT_SHAPE",
    /// Legacy code reserved for a retired nested-array validation restriction.
    ///
    /// Current recursive structured-input validation does not emit this code
    /// for JSON/YAML-compatible values, but it remains part of the public
    /// diagnostic enum for compatibility.
    ErrValNestedArrayUnsupported => "ERR_VAL_NESTED_ARRAY_UNSUPPORTED",
    /// Frontmatter declarations contained duplicate variables.
    ErrValDuplicate => "ERR_VAL_DUPLICATE",
    /// Frontmatter used both defaults sections and `input_defaults` overrides them.
    WarnValConflictingDefaultSections => "WARN_VAL_CONFLICTING_DEFAULT_SECTIONS",
    /// The first frontmatter block contained an ignored top-level key.
    WarnConfigUnknownFrontmatterKey => "WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY",
    /// `--all` was requested for a template without stacked headers.
    WarnConfigSinglePassAllFallback => "WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK",
    /// A template uses a redundant frontmatter/YAML safety filter chain.
    WarnLintRedundantFilterChain => "WARN_LINT_REDUNDANT_FILTER_CHAIN",
    /// A JSON template uses the manually quoted legacy interpolation shape.
    WarnJsonLegacyEscapeMode => "WARN_JSON_LEGACY_ESCAPE_MODE",
    /// A quoted JSON placeholder expression is too complex to classify safely.
    WarnJsonQuotedPlaceholder => "WARN_JSON_QUOTED_PLACEHOLDER",
    /// A JSON placeholder shape is incompatible with the effective mode.
    ErrJsonModeContract => "ERR_JSON_MODE_CONTRACT",
    /// An included template explicitly declares a JSON mode that conflicts
    /// with the root template's effective mode.
    ErrJsonModeIncludeConflict => "ERR_JSON_MODE_INCLUDE_CONFLICT",
    /// A template body was empty when content was required.
    ErrValEmpty => "ERR_VAL_EMPTY",
    /// The root template omitted a frontmatter block.
    ErrValMissingFrontmatter => "ERR_VAL_MISSING_FRONTMATTER",
    /// A required variable was still missing after context merge.
    ErrValMissingRequired => "ERR_VAL_MISSING_REQUIRED",
    /// A required nested field path was missing inside a present object.
    ErrValMissingNestedField => "ERR_VAL_MISSING_NESTED_FIELD",
    /// Nested required-path traversal encountered the wrong intermediate shape.
    ErrValShapeMismatch => "ERR_VAL_SHAPE_MISMATCH",
    /// A required variable consumed by a bare for-loop was not an array.
    ErrValArrayShapeMismatch => "ERR_VAL_ARRAY_SHAPE_MISMATCH",
    /// A referenced token was not declared in frontmatter.
    ErrValUndeclaredToken => "ERR_VAL_UNDECLARED_TOKEN",
    /// A caller-provided variable was not declared or referenced.
    ErrValExtraInput => "ERR_VAL_EXTRA_INPUT",
    /// A referenced variable had no value binding at render time.
    ErrValUnboundVariable => "ERR_VAL_UNBOUND_VARIABLE",
    /// A variable was not provided explicitly and a default value was used.
    InfoValDefaultUsed => "INFO_VAL_DEFAULT_USED",
    /// The CLI attempted to read stdin twice for incompatible inputs.
    ErrRenderStdinDoubleRead => "ERR_RENDER_STDIN_DOUBLE_READ",
    /// Template syntax or engine evaluation failed.
    ErrRenderTemplate => "ERR_RENDER_TEMPLATE",
    /// A template explicitly raised an exception.
    ErrRenderRaised => "ERR_RENDER_RAISED",
    /// Output writing or materialization failed.
    ErrRenderWrite => "ERR_RENDER_WRITE",
    /// JSON Lines append requires one JSON object.
    ErrRenderAppendNotObject => "ERR_RENDER_APPEND_NOT_OBJECT",
    /// JSON Lines append target has an incomplete final record.
    ErrRenderAppendNoFinalNewline => "ERR_RENDER_APPEND_NO_FINAL_NEWLINE",
    /// A write was refused because the target was read-only.
    ErrConfigReadonly => "ERR_CONFIG_READONLY",
    /// An otherwise uncategorized CLI usage or startup error occurred.
    ErrCliUsage => "ERR_CLI_USAGE",
    /// A command or helper was invoked in an incompatible mode.
    ErrConfigMode => "ERR_CONFIG_MODE",
    /// JSON escape mode was declared for a non-JSON template.
    ErrJsonEscapeModeNonJson => "ERR_JSON_ESCAPE_MODE_NON_JSON",
    /// Legacy JSON interpolation received a non-string value in a quoted slot.
    ErrJsonLegacyNonString => "ERR_JSON_LEGACY_NON_STRING",
    /// Rendered JSON failed the complete-body parser gate.
    ErrRenderJsonMalformed => "ERR_RENDER_JSON_MALFORMED",
    /// Rendered JSON exceeded the supported nesting limit.
    ErrRenderJsonDepthLimit => "ERR_RENDER_JSON_DEPTH_LIMIT",
    /// A configuration or text file could not be read as valid text.
    ErrConfigRead => "ERR_CONFIG_READ",
    /// Configuration or YAML parsing failed.
    ErrConfigParse => "ERR_CONFIG_PARSE",
    /// A var-file contained an unsupported structure.
    ErrConfigVarfile => "ERR_CONFIG_VARFILE",
    /// A named example or template pack could not be found.
    ErrConfigPackNotFound => "ERR_CONFIG_PACK_NOT_FOUND",
    /// A requested CLI help topic was not registered.
    ErrConfigHelpTopicNotFound => "ERR_CONFIG_HELP_TOPIC_NOT_FOUND",
    /// A named template pack was not renderable by name.
    ErrConfigPackNotRenderable => "ERR_CONFIG_PACK_NOT_RENDERABLE",
    /// A template import target already exists.
    ErrConfigTemplateExists => "ERR_CONFIG_TEMPLATE_EXISTS",
    /// An extraction request violates the in-memory contract.
    ErrExtractInvalidRequest => "ERR_EXTRACT_INVALID_REQUEST",
    /// The rendered extraction input is malformed XML.
    ErrExtractMalformed => "ERR_EXTRACT_MALFORMED",
    /// The template uses syntax outside the supported extraction subset.
    ErrExtractUnsupported => "ERR_EXTRACT_UNSUPPORTED",
    /// The extraction result has more than one structural interpretation.
    ErrExtractAmbiguous => "ERR_EXTRACT_AMBIGUOUS",
    /// A declared extraction occurrence was not observed in the rendered XML.
    WarnExtractNotObserved => "WARN_EXTRACT_NOT_OBSERVED",
    /// Extraction evidence is insufficient for a high-confidence report.
    WarnExtractLowConfidence => "WARN_EXTRACT_LOW_CONFIDENCE",
    /// Bytes were removed from an approved rendered XML preamble.
    WarnExtractDirtyPrefixStripped => "WARN_EXTRACT_DIRTY_PREFIX_STRIPPED",
    /// The rendered JSON input is malformed.
    ErrExtractJsonMalformed => "ERR_EXTRACT_JSON_MALFORMED",
    /// A JSON object contains a duplicate key.
    ErrExtractJsonDuplicateKey => "ERR_EXTRACT_JSON_DUPLICATE_KEY",
    /// A known-template JSON path is absent from the rendered value.
    ErrExtractJsonPathMissing => "ERR_EXTRACT_JSON_PATH_MISSING",
    /// A rendered JSON value differs from the known-template structure.
    ErrExtractJsonShapeMismatch => "ERR_EXTRACT_JSON_SHAPE_MISMATCH",
    /// A JSON placeholder occurs in an unsupported value shape.
    ErrExtractJsonValueUnsupported => "ERR_EXTRACT_JSON_VALUE_UNSUPPORTED",
    /// A JSON variable occurs at multiple distinct paths.
    ErrExtractJsonAmbiguous => "ERR_EXTRACT_JSON_AMBIGUOUS",
    /// A template expression is outside the supported known-template subset.
    ErrExtractTemplateUnsupported => "ERR_EXTRACT_TEMPLATE_UNSUPPORTED",
    /// A rendered XML element name differs from the known template.
    ErrExtractXmlElementMismatch => "ERR_EXTRACT_XML_ELEMENT_MISMATCH",
    /// A rendered XML attribute shape differs from the known template.
    ErrExtractXmlAttributeMismatch => "ERR_EXTRACT_XML_ATTRIBUTE_MISMATCH",
    /// A rendered XML child-node shape differs from the known template.
    ErrExtractXmlChildStructureMismatch => "ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH",
    /// XML structural matching encountered a static-content mismatch.
    ErrExtractXmlStaticMismatch => "ERR_EXTRACT_XML_STATIC_MISMATCH",
    /// XML control-flow syntax cannot be reversed by known-template matching.
    ErrExtractXmlControlFlowUnsupported => "ERR_EXTRACT_XML_CONTROL_FLOW_UNSUPPORTED",
    /// XML element names contain unsupported dynamic expressions.
    ErrExtractXmlDynamicElementName => "ERR_EXTRACT_XML_DYNAMIC_ELEMENT_NAME",
    /// XML namespaces are outside the supported unambiguous subset.
    ErrExtractXmlNamespaceUnsupported => "ERR_EXTRACT_XML_NAMESPACE_UNSUPPORTED",
    /// The requested extraction format is not supported by this surface.
    ErrExtractFormatUnsupported => "ERR_EXTRACT_FORMAT_UNSUPPORTED",
    /// The rendered YAML is malformed or not one valid document.
    ErrExtractYamlMalformed => "ERR_EXTRACT_YAML_MALFORMED",
    /// A YAML mapping repeats a key.
    ErrExtractYamlDuplicateKey => "ERR_EXTRACT_YAML_DUPLICATE_KEY",
    /// A YAML alias or anchor is outside the extraction contract.
    ErrExtractYamlAliasUnsupported => "ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED",
    /// More than one YAML document was supplied.
    ErrExtractYamlDocumentStream => "ERR_EXTRACT_YAML_DOCUMENT_STREAM",
    /// A known-template YAML path is absent from the rendered document.
    ErrExtractYamlPathMissing => "ERR_EXTRACT_YAML_PATH_MISSING",
    /// The rendered YAML shape differs from the known template.
    ErrExtractYamlShapeMismatch => "ERR_EXTRACT_YAML_SHAPE_MISMATCH",
    /// A YAML placeholder occurs outside a supported string scalar.
    ErrExtractYamlValueUnsupported => "ERR_EXTRACT_YAML_VALUE_UNSUPPORTED",
    /// A YAML variable occurs at multiple distinct paths.
    ErrExtractYamlAmbiguous => "ERR_EXTRACT_YAML_AMBIGUOUS",
    /// The rendered TOML input is malformed.
    ErrExtractTomlMalformed => "ERR_EXTRACT_TOML_MALFORMED",
    /// An extraction input exceeded a configured size, depth, or occurrence bound.
    ErrExtractInputLimit => "ERR_EXTRACT_INPUT_LIMIT",
    /// A TOML document or table contains a duplicate key.
    ErrExtractTomlDuplicateKey => "ERR_EXTRACT_TOML_DUPLICATE_KEY",
    /// A known-template TOML path is absent from the rendered document.
    ErrExtractTomlPathMissing => "ERR_EXTRACT_TOML_PATH_MISSING",
    /// The rendered TOML shape differs from the known template.
    ErrExtractTomlShapeMismatch => "ERR_EXTRACT_TOML_SHAPE_MISMATCH",
    /// A TOML placeholder occurs outside a supported string value.
    ErrExtractTomlValueUnsupported => "ERR_EXTRACT_TOML_VALUE_UNSUPPORTED",
    /// A TOML variable occurs at multiple distinct paths.
    ErrExtractTomlAmbiguous => "ERR_EXTRACT_TOML_AMBIGUOUS",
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
            (ErrCliUsage, "ERR_CLI_USAGE"),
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

        assert_eq!(codes.len(), 89);
        assert_eq!(DiagnosticCode::ALL.len(), codes.len());
        for (code, spelling) in codes {
            match code {
                ErrResolveNotFound
                | ErrResolveEscape
                | ErrResolveAmbiguous
                | ErrIncludeEscape
                | ErrIncludeNotFound
                | ErrIncludePermissionDenied
                | ErrIncludeIsADirectory
                | ErrIncludeFilesystemLoop
                | ErrIncludeCycle
                | ErrIncludeDepth
                | ErrIncludeDynamicUnresolved
                | ErrValObjectShape
                | ErrValNestedArrayUnsupported
                | ErrValDuplicate
                | WarnValConflictingDefaultSections
                | WarnConfigUnknownFrontmatterKey
                | WarnConfigSinglePassAllFallback
                | WarnLintRedundantFilterChain
                | WarnJsonLegacyEscapeMode
                | WarnJsonQuotedPlaceholder
                | ErrJsonModeContract
                | ErrJsonModeIncludeConflict
                | ErrValEmpty
                | ErrValMissingFrontmatter
                | ErrValMissingRequired
                | ErrValMissingNestedField
                | ErrValShapeMismatch
                | ErrValArrayShapeMismatch
                | ErrValUndeclaredToken
                | ErrValExtraInput
                | ErrValUnboundVariable
                | InfoValDefaultUsed
                | ErrRenderStdinDoubleRead
                | ErrRenderTemplate
                | ErrRenderRaised
                | ErrRenderWrite
                | ErrRenderAppendNotObject
                | ErrRenderAppendNoFinalNewline
                | ErrConfigReadonly
                | ErrCliUsage
                | ErrConfigMode
                | ErrJsonEscapeModeNonJson
                | ErrJsonLegacyNonString
                | ErrRenderJsonMalformed
                | ErrRenderJsonDepthLimit
                | ErrConfigRead
                | ErrConfigParse
                | ErrConfigVarfile
                | ErrConfigPackNotFound
                | ErrConfigHelpTopicNotFound
                | ErrConfigPackNotRenderable
                | ErrConfigTemplateExists
                | ErrExtractInvalidRequest
                | ErrExtractMalformed
                | ErrExtractUnsupported
                | ErrExtractAmbiguous
                | WarnExtractNotObserved
                | WarnExtractLowConfidence
                | WarnExtractDirtyPrefixStripped
                | ErrExtractJsonMalformed
                | ErrExtractJsonDuplicateKey
                | ErrExtractJsonPathMissing
                | ErrExtractJsonShapeMismatch
                | ErrExtractJsonValueUnsupported
                | ErrExtractJsonAmbiguous
                | ErrExtractTemplateUnsupported
                | ErrExtractXmlElementMismatch
                | ErrExtractXmlAttributeMismatch
                | ErrExtractXmlChildStructureMismatch
                | ErrExtractXmlStaticMismatch
                | ErrExtractXmlControlFlowUnsupported
                | ErrExtractXmlDynamicElementName
                | ErrExtractXmlNamespaceUnsupported
                | ErrExtractFormatUnsupported
                | ErrExtractYamlMalformed
                | ErrExtractYamlDuplicateKey
                | ErrExtractYamlAliasUnsupported
                | ErrExtractYamlDocumentStream
                | ErrExtractYamlPathMissing
                | ErrExtractYamlShapeMismatch
                | ErrExtractYamlValueUnsupported
                | ErrExtractYamlAmbiguous
                | ErrExtractTomlMalformed
                | ErrExtractInputLimit
                | ErrExtractTomlDuplicateKey
                | ErrExtractTomlPathMissing
                | ErrExtractTomlShapeMismatch
                | ErrExtractTomlValueUnsupported
                | ErrExtractTomlAmbiguous => assert!(DiagnosticCode::ALL.contains(&code)),
            }
            assert_eq!(code.as_str(), spelling);
            assert_eq!(
                serde_json::to_string(&code).unwrap(),
                format!("\"{spelling}\"")
            );
        }
    }
}

#[cfg(test)]
mod explicit_spelling_tests {
    use serde::{Deserialize, Serialize};

    diagnostic_codes! {
        /// A wire name independent of the Rust identifier.
        IdentifierDiffers => "CUSTOM_SPELLING",
    }

    #[test]
    fn diagnostic_code_serde_uses_declared_table_spelling() {
        let code = DiagnosticCode::ALL[0];
        assert_eq!(code.as_str(), "CUSTOM_SPELLING");
        assert_eq!(
            serde_json::to_string(&code).unwrap(),
            r#""CUSTOM_SPELLING""#
        );
        assert_eq!(
            serde_json::from_str::<DiagnosticCode>(r#""CUSTOM_SPELLING""#).unwrap(),
            code
        );
    }
}
