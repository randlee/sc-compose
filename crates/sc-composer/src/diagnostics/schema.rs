use std::fmt;

use serde::{Deserialize, Serialize};

use super::code_table::{ALL_CODES, CODE_ROWS};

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

/// Error class owning a diagnostic code. Adapters map it to their own outcome
/// (CLI exit status, Python exception class). `Notice` is for warnings and
/// informational codes.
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

/// Canonical stable diagnostic code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DiagnosticCode {
    /// No matching template or profile was found.
    ErrResolveNotFound,
    /// The template path escapes the configured roots.
    ErrResolveEscape,
    /// Multiple matching templates or profiles were found.
    ErrResolveAmbiguous,
    /// An include path escaped the configured confinement root.
    ErrIncludeEscape,
    /// An include target could not be resolved.
    ErrIncludeNotFound,
    /// An include target or resolved template path exists but could not be
    /// read due to filesystem permissions.
    ErrIncludePermissionDenied,
    /// An include directive resolved to a directory instead of a file.
    ErrIncludeIsADirectory,
    /// An include chain traversed a filesystem symlink loop.
    ErrIncludeFilesystemLoop,
    /// The include graph re-entered an active file, forming a cycle.
    ErrIncludeCycle,
    /// The include graph exceeded the configured maximum depth.
    ErrIncludeDepth,
    /// An include target could not be enumerated as a static dependency.
    ErrIncludeDynamicUnresolved,
    /// Structured object input used an unsupported shape.
    ErrValObjectShape,
    /// Legacy code reserved for a retired nested-array validation restriction.
    ///
    /// Current recursive structured-input validation does not emit this code
    /// for JSON/YAML-compatible values, but it remains part of the public
    /// diagnostic enum for compatibility.
    ErrValNestedArrayUnsupported,
    /// Frontmatter declarations contained duplicate variables.
    ErrValDuplicate,
    /// Frontmatter used both defaults sections and `input_defaults` overrides them.
    WarnValConflictingDefaultSections,
    /// The first frontmatter block contained an ignored top-level key.
    WarnConfigUnknownFrontmatterKey,
    /// `--all` was requested for a template without stacked headers.
    WarnConfigSinglePassAllFallback,
    /// A private Beads staging directory could not be removed.
    WarnBeadsStagingCleanup,
    /// A configuration file could not be parsed.
    WarnConfigFileUnparsable,
    /// A configuration file could not be read.
    WarnConfigFileUnreadable,
    /// A configuration key is not supported.
    WarnConfigUnknownKey,
    /// A configured root is missing.
    WarnConfigRootMissing,
    /// A configured root is not a directory.
    WarnConfigRootNotFolder,
    /// A configuration value is invalid.
    WarnConfigInvalidValue,
    /// A template uses a redundant frontmatter/YAML safety filter chain.
    WarnLintRedundantFilterChain,
    /// A JSON template uses the manually quoted legacy interpolation shape.
    WarnJsonLegacyEscapeMode,
    /// A quoted JSON placeholder expression is too complex to classify safely.
    WarnJsonQuotedPlaceholder,
    /// A JSON placeholder shape is incompatible with the effective mode.
    ErrJsonModeContract,
    /// An included template explicitly declares a JSON mode that conflicts
    /// with the root template's effective mode.
    ErrJsonModeIncludeConflict,
    /// A template body was empty when content was required.
    ErrValEmpty,
    /// The root template omitted a frontmatter block.
    ErrValMissingFrontmatter,
    /// A required variable was still missing after context merge.
    ErrValMissingRequired,
    /// A required nested field path was missing inside a present object.
    ErrValMissingNestedField,
    /// Nested required-path traversal encountered the wrong intermediate shape.
    ErrValShapeMismatch,
    /// A required variable consumed by a bare for-loop was not an array.
    ErrValArrayShapeMismatch,
    /// A referenced token was not declared in frontmatter.
    ErrValUndeclaredToken,
    /// A caller-provided variable was not declared or referenced.
    ErrValExtraInput,
    /// A referenced variable had no value binding at render time.
    ErrValUnboundVariable,
    /// A variable was not provided explicitly and a default value was used.
    InfoValDefaultUsed,
    /// The CLI attempted to read stdin twice for incompatible inputs.
    ErrRenderStdinDoubleRead,
    /// Template syntax or engine evaluation failed.
    ErrRenderTemplate,
    /// A template explicitly raised an exception.
    ErrRenderRaised,
    /// Output writing or materialization failed.
    ErrRenderWrite,
    /// JSON Lines append requires one JSON object.
    ErrRenderAppendNotObject,
    /// JSON Lines append target has an incomplete final record.
    ErrRenderAppendNoFinalNewline,
    /// A write was refused because the target was read-only.
    ErrConfigReadonly,
    /// A command or helper was invoked in an incompatible mode.
    ErrConfigMode,
    /// JSON escape mode was declared for a non-JSON template.
    ErrJsonEscapeModeNonJson,
    /// Legacy JSON interpolation received a non-string value in a quoted slot.
    ErrJsonLegacyNonString,
    /// Rendered JSON failed the complete-body parser gate.
    ErrRenderJsonMalformed,
    /// Rendered JSON exceeded the supported nesting limit.
    ErrRenderJsonDepthLimit,
    /// A configuration or text file could not be read as valid text.
    ErrConfigRead,
    /// Configuration or YAML parsing failed.
    ErrConfigParse,
    /// A var-file contained an unsupported structure.
    ErrConfigVarfile,
    /// A named example or template pack could not be found.
    ErrConfigPackNotFound,
    /// A requested CLI help topic was not registered.
    ErrConfigHelpTopicNotFound,
    /// A named template pack was not renderable by name.
    ErrConfigPackNotRenderable,
    /// A template import target already exists.
    ErrConfigTemplateExists,
    /// An extraction request violates the in-memory contract.
    ErrExtractInvalidRequest,
    /// The rendered extraction input is malformed XML.
    ErrExtractMalformed,
    /// The template uses syntax outside the supported extraction subset.
    ErrExtractUnsupported,
    /// The extraction result has more than one structural interpretation.
    ErrExtractAmbiguous,
    /// A declared extraction occurrence was not observed in the rendered XML.
    WarnExtractNotObserved,
    /// Extraction evidence is insufficient for a high-confidence report.
    WarnExtractLowConfidence,
    /// Bytes were removed from an approved rendered XML preamble.
    WarnExtractDirtyPrefixStripped,
    /// The rendered JSON input is malformed.
    ErrExtractJsonMalformed,
    /// A JSON object contains a duplicate key.
    ErrExtractJsonDuplicateKey,
    /// A known-template JSON path is absent from the rendered value.
    ErrExtractJsonPathMissing,
    /// A rendered JSON value differs from the known-template structure.
    ErrExtractJsonShapeMismatch,
    /// A JSON placeholder occurs in an unsupported value shape.
    ErrExtractJsonValueUnsupported,
    /// A JSON variable occurs at multiple distinct paths.
    ErrExtractJsonAmbiguous,
    /// A template expression is outside the supported known-template subset.
    ErrExtractTemplateUnsupported,
    /// Static raw text differs from the known template.
    ErrExtractRawStaticMismatch,
    /// A rendered XML element name differs from the known template.
    ErrExtractXmlElementMismatch,
    /// A rendered XML attribute shape differs from the known template.
    ErrExtractXmlAttributeMismatch,
    /// A rendered XML child-node shape differs from the known template.
    ErrExtractXmlChildStructureMismatch,
    /// XML structural matching encountered a static-content mismatch.
    ErrExtractXmlStaticMismatch,
    /// XML control-flow syntax cannot be reversed by known-template matching.
    ErrExtractXmlControlFlowUnsupported,
    /// XML element names contain unsupported dynamic expressions.
    ErrExtractXmlDynamicElementName,
    /// XML namespaces are outside the supported unambiguous subset.
    ErrExtractXmlNamespaceUnsupported,
    /// The requested extraction format is not supported by this surface.
    ErrExtractFormatUnsupported,
    /// The rendered YAML is malformed or not one valid document.
    ErrExtractYamlMalformed,
    /// A YAML mapping repeats a key.
    ErrExtractYamlDuplicateKey,
    /// A YAML alias or anchor is outside the extraction contract.
    ErrExtractYamlAliasUnsupported,
    /// More than one YAML document was supplied.
    ErrExtractYamlDocumentStream,
    /// A known-template YAML path is absent from the rendered document.
    ErrExtractYamlPathMissing,
    /// The rendered YAML shape differs from the known template.
    ErrExtractYamlShapeMismatch,
    /// A YAML placeholder occurs outside a supported string scalar.
    ErrExtractYamlValueUnsupported,
    /// A YAML variable occurs at multiple distinct paths.
    ErrExtractYamlAmbiguous,
    /// The rendered TOML input is malformed.
    ErrExtractTomlMalformed,
    /// An extraction input exceeded a configured size, depth, or occurrence bound.
    ErrExtractInputLimit,
    /// A TOML document or table contains a duplicate key.
    ErrExtractTomlDuplicateKey,
    /// A known-template TOML path is absent from the rendered document.
    ErrExtractTomlPathMissing,
    /// The rendered TOML shape differs from the known template.
    ErrExtractTomlShapeMismatch,
    /// A TOML placeholder occurs outside a supported string value.
    ErrExtractTomlValueUnsupported,
    /// A TOML variable occurs at multiple distinct paths.
    ErrExtractTomlAmbiguous,
}

impl DiagnosticCode {
    /// Canonical list of every stable diagnostic code.
    pub const ALL: &[Self] = &ALL_CODES;

    /// Return the stable string representation of the code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        CODE_ROWS[self as usize].0
    }

    /// Return the error class that owns this code.
    #[must_use]
    pub const fn class(self) -> ErrorClass {
        CODE_ROWS[self as usize].1
    }
}

#[cfg(test)]
mod tests {
    use super::DiagnosticSeverity;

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
}
