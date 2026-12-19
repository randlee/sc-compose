# Composer conversion contract (phase aa, wave 2)

Rule (Rand): where a prototype exists the commit is the spec. The Include slice is the final prototype `f7dd164c 8fca2307 4de217bb` (branch scratch/phase-aa-composer-include, onto w1_1). Everything else is specified here by file:line.

## 1. Public shape after wave 2 (sc-composer)

```rust
pub use sc_error::Error as ComposeError;            // alias; variants and family types removed
pub mod codes { /* error_codes! output: 7 Class consts, 90 Code consts, ALL, CLASSES, CATALOG, ctors */ }
pub struct IncludeChain(pub Vec<PathBuf>);          // detail; include_chain(&Error) -> &[PathBuf]
pub struct RecoveryHints(pub Vec<RecoveryHint>);    // detail; recovery_hints(&Error) -> &[RecoveryHint]
pub struct RenderLocation { pub template_name: Option<String>, pub line: Option<usize>, pub column: Option<usize>,
    pub line_text: Option<String>, pub source: Option<SourceLocation>, pub pass_input_path: Option<PathBuf> }
pub struct ValidationDiagnostics(pub Vec<Diagnostic>);   // diagnostics(&Error) -> Vec<Diagnostic>
pub fn error_location(&Error) -> Option<usize>;  pub fn error_column(&Error) -> Option<usize>;
pub fn include_chain(&Error) -> &[PathBuf];      pub fn recovery_hints(&Error) -> &[RecoveryHint];
pub fn diagnostics(&Error) -> Vec<Diagnostic>;   pub fn public_path_display(&Path) -> String; // W2.3
pub struct Diagnostic { pub code: sc_error::Code, .. }   // serde writes the wire; reads via codes::ALL, unknown wire = serde error
pub struct ExtractionDiagnostic { pub code: sc_error::Code, .. }
// WriteError, OutputCheckError, InvalidInputValueError stay; their code field becomes sc_error::Code.
```
`pub(crate) trait ErrorExt { fn with_recovery_hint(self, RecoveryHint) -> Self; fn with_include_chain(self, Vec<PathBuf>) -> Self; }` keeps call-site shape (one definition, replaces `error/core.rs`).

## 2. with_class sites (class differs from the code row)
| site | code | class |
|---|---|---|
| lint_operations.rs:250 | ERR_RENDER_WRITE | CONFIG |
| include/expansion.rs:351,358,368 | ERR_CONFIG_READ | INCLUDE |
| include/fingerprint.rs:38,67,88 | ERR_CONFIG_READ | INCLUDE |
| resolver.rs:123 (run-time `filesystem_failure` code) | ERR_INCLUDE_PERMISSION_DENIED / ERR_INCLUDE_FILESYSTEM_LOOP / ERR_RESOLVE_NOT_FOUND | RESOLVE always |
| frontmatter/normalizer.rs:140 | ERR_CONFIG_PARSE | VALIDATION |
| var_file/validate.rs:23 | ERR_VAL_OBJECT_SHAPE | CONFIG |
| verify.rs:79 | ERR_RESOLVE_NOT_FOUND / ERR_CONFIG_READ / ERR_CONFIG_PARSE (run-time) | CONFIG |
| template_edit.rs:23,26 | ERR_RESOLVE_NOT_FOUND | CONFIG |
| render_check.rs:39 | ERR_RENDER_JSON_MALFORMED / ERR_RENDER_JSON_DEPTH_LIMIT (inside the validation error) | VALIDATION |
| renderer.rs:464 | ERR_VAL_UNBOUND_VARIABLE | RENDER (v1.9.0 raised it as RenderError: exit 2, ScRenderError) |
Each is +1 line. renderer.rs:464 is the 15th site (ADR-0029 D2 table, with_class(RENDER)); the ADR table and the w2_5.sub-4 bead carry it.

## 3. with_severity sites (code row default differs)
validation/diagnostics.rs:58 (ERR_VAL_UNDECLARED_TOKEN, `strict_undeclared_variables`), :224 (ERR_VAL_UNBOUND_VARIABLE via `policy_target`), :264 (ERR_VAL_EXTRA_INPUT via `policy_target`); template_lint.rs:119-140 (ERR_JSON_MODE_CONTRACT Error / WARN_JSON_LEGACY_ESCAPE_MODE Warning by `JsonEscapeMode`). All other Warn/Info rows use the row severity; ERR_VAL_MISSING_FRONTMATTER is Warning at validation/diagnostics.rs:289-297 via `with_severity(Warning)` (row is Error, v1.9.0 passed `DiagnosticSeverity::Warning`).

## 4. Run-time code selection (`Error::from_code(code, detail)`)
diagnostics/filesystem.rs:31-49 (`filesystem_error_code`, stays a const fn over row consts), verify.rs:73-79, template_edit.rs:60-66, renderer.rs:484-496, validation/required_paths.rs:40-54,103-119, extract/error/rows.rs (`ErrorSpec.code: sc_error::Code`).

## 5. Removed items and replacements (CHANGELOG lines, one each)
| removed | replacement |
|---|---|
| ConfigError, IncludeError, ResolveError, ValidationError, RenderError, ExtractError | `sc_composer::ComposeError` (= `sc_error::Error`); construct with `codes::err_*` |
| ComposeError variants (Config/Include/Resolve/Validation/Render/Extract) | `Error::class()` against `codes::CONFIG` etc. |
| DiagnosticCode, ALL_CODES, CODE_ROWS, `DiagnosticCode::as_str/class/ALL` | `sc_error::Code` (`code.wire()`, `code.class()`), `codes::ALL` |
| ErrorClass | `sc_error::Class` (`codes::RESOLVE` ..) |
| fill (doc-hidden) | `sc_error::fill` (never panics; `<missing:name>`) |
| accessors `.location() .column() .include_chain() .recovery_hints() .diagnostics() .attempted_paths() .backtrace()` | `error_location .. diagnostics` free functions; `attempted_paths` read via `Error::detail::<AttemptedPaths>()`; `backtrace` removed |
| `RenderError` Display "template rendering failed" | Display is the row message (behaviour change, not contract) |
| Diagnostic deserialize of the six moved WARN_CONFIG_* wires (no product code deserializes a Diagnostic; the only call is the test at diagnostics/envelope.rs:88) | unknown wire is a serde error (CHANGELOG: those six wires live in sc-compose-config) |
Migration mapping lives in these CHANGELOG lines only.

## 6. Budget arithmetic (production lines, counted with sc-lint 0.8.9)
Baseline: `sc-lint lint line-counts --json` on the plan-head tree, sc-composer production 12440. Each figure below was counted on a scratch copy of the files with the designed change applied, then multiplied by 0.80-0.90 (removal) or 1.10-1.20 (growth); the bead text carries the same arithmetic.

| bead | counted | x factor | budget |
|---|---|---|---|
| w2_3 path_display.rs 9 + lib.rs 2 | +11 | 1.10-1.20 = 12.1-13.2 | +13 |
| w2_4 codes.rs 93 + details.rs 76 + lib.rs 4 | +173 | 1.10-1.20 = 190.3-207.6 | +200 |
| w2_5.sub-1 Include prototype `f7dd164c 8fca2307 4de217bb`, 12440 -> 12451 | +11 | 1.10-1.20 = 12.1-13.2 | +13 |
| w2_5.sub-2 resolve/io conversions -37, +5 with_class | -32 | 0.80-0.90 = -25.6 to -28.8 | -27 |
| w2_5.sub-3 validation/config conversions -49, +2 with_class, +6 with_severity | -41 | 0.80-0.90 = -32.8 to -36.9 | -35 |
| w2_5.sub-4 render_error.rs 131, render_check -2, +2 with_class | +131 | 1.10-1.20 = 144.1-157.2 | +150 |
| w2_5.sub-5 extract/error.rs 314 -> 185 | -129 | 0.80-0.90 = -103.2 to -116.1 | -110 |
| w2_5.sub-6 tests, sub-7 merge | 0 | | 0 |
| w2_5 coordinator = sum of its children | | | -9 |
| w2_7 deletions 12440 -> 11738 | -702 | 0.80-0.90 = -561.6 to -631.8 | -600 |

Wave total for sc-composer: 13 + 200 - 9 - 600 = -396 production lines. codes.rs rows count as production here; `schema.rs` is not an excluded file (only `messages.rs`, `extract/error/rows.rs` and `diagnostics/code_table.rs` are, and `code_table.rs` is deleted by w2_7). The 10-row Include prototype table in codes.rs is inside the w2_4 count if comp-jgv1z is answered with option (a) or (b) ordering; its sub-1 measure of +11 already includes it, so a double count of at most 12 lines remains until that decision.

## 7. Internal production sites by file:line (generated)
Production lines in crates/sc-composer/src that construct or consume a family error, ErrorSpec, with_recovery_hint, with_include_chain, source or fill. Each is converted by the sub-bead owning its file group (W2.5). Test code is converted by W2.5.5.

| file | lines |
|---|---|
| crates/sc-composer/src/types.rs | 67, 84 |
| crates/sc-composer/src/variables.rs | 21, 39, 47, 48, 49, 80, 81, 82, 94, 95, 96, 98 |
| crates/sc-composer/src/renderer.rs | 316, 394, 459, 460, 464, 475, 480, 490, 494, 506, 524 |
| crates/sc-composer/src/template_edit.rs | 22, 31, 33, 39, 40, 55, 61, 62, 63 |
| crates/sc-composer/src/composer.rs | 232, 233, 341, 400, 401, 402, 416, 417, 418 |
| crates/sc-composer/src/error.rs | 79, 80, 81, 82, 83 |
| crates/sc-composer/src/multi_pass.rs | 22, 27, 28, 29, 74, 75 |
| crates/sc-composer/src/lib.rs | 12 |
| crates/sc-composer/src/render_check.rs | 39, 40, 108, 109, 110, 112, 113, 314, 406, 407, 424, 425, 507 |
| crates/sc-composer/src/frontmatter_init.rs | 21 |
| crates/sc-composer/src/checked_validate.rs | 61, 62, 63, 64, 65 |
| crates/sc-composer/src/write_output.rs | 70, 79, 132, 177, 203, 207, 217, 240, 250, 251, 257, 277, 278, 290, 321, 328 |
| crates/sc-composer/src/template_init.rs | 46, 47, 48, 98, 99, 102, 111, 176, 177, 178, 204, 205, 206 |
| crates/sc-composer/src/preflight.rs | 29 |
| crates/sc-composer/src/verify.rs | 74, 75, 76, 78, 79, 80, 81, 125, 126, 127, 129, 131, 136, 137 |
| crates/sc-composer/src/template_header.rs | 42, 43, 46 |
| crates/sc-composer/src/lint_operations.rs | 233, 234, 237, 250, 251, 252, 254, 255, 281 |
| crates/sc-composer/src/template_lint.rs | 105, 110, 123, 128, 129, 135, 136, 143, 212, 213, 214, 216, 219, 253 |
| crates/sc-composer/src/resolver.rs | 88, 89, 103, 104, 105, 107, 123, 124, 128, 129, 130, 164, 199, 200, 225, 226, 232, 233 |
| crates/sc-composer/src/init_workspace.rs | 19, 20, 21, 23, 35, 36, 44, 45, 46, 48, 58, 59, 60, 62, 122, 123, 124, 126, 138, 139, 140, 142 |
| crates/sc-composer/src/directive_inspection.rs | 52, 53, 58, 59, 62, 63, 71, 72, 75, 76, 230, 231, 244, 245 |
| crates/sc-composer/src/include/fingerprint.rs | 38, 39, 40, 67, 68, 69, 73, 77, 78, 79, 88, 89, 90 |
| crates/sc-composer/src/include/path.rs | 22, 45, 46, 49, 50, 51 |
| crates/sc-composer/src/include/expansion.rs | 191, 192, 193, 201, 202, 203, 330, 331, 351, 358, 359, 360, 368, 369, 370, 373 |
| crates/sc-composer/src/var_file/mod.rs | 28, 29, 30, 32, 33, 64, 82, 83, 86, 87, 88, 89, 91, 92, 93, 95, 96 |
| crates/sc-composer/src/var_file/validate.rs | 17, 18, 19, 23, 25 |
| crates/sc-composer/src/var_file/yaml.rs | 123, 124 |
| crates/sc-composer/src/frontmatter/duplicates.rs | 153 |
| crates/sc-composer/src/frontmatter/normalizer.rs | 44, 81, 82, 83, 85, 104, 121, 122, 123, 125, 130, 140, 141, 142 |
| crates/sc-composer/src/frontmatter/parser.rs | 31, 32, 33, 35, 40, 41, 44, 45, 112, 113, 116, 199, 200 |
| crates/sc-composer/src/diagnostics/filesystem.rs | 37, 38, 40, 45, 46, 47 |
| crates/sc-composer/src/diagnostics/code_table.rs | 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102, 103, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148, 149, 150, 151, 152, 153, 154, 155, 156, 157, 158, 159, 160, 161, 162, 163, 164, 165, 166, 167, 168, 169, 170, 171, 172, 173, 174, 175, 176, 177, 178, 179, 180, 181, 182, 185, 187, 190, 192, 193, 194, 195, 196, 197, 198, 199, 200, 201, 202, 203, 204, 205, 206, 207, 208, 209 |
| crates/sc-composer/src/extract/xml.rs | 85, 86, 89, 156, 168, 170, 206, 208, 214, 279, 286 |
| crates/sc-composer/src/extract/json_limits.rs | 12 |
| crates/sc-composer/src/extract/yaml_limits.rs | 32, 41 |
| crates/sc-composer/src/extract/error.rs | 99, 111, 124, 174, 267, 274, 289, 297, 302, 303, 304, 305, 306, 307, 308, 309, 320, 337, 338, 357, 365, 372, 373, 374, 375, 376, 377 |
| crates/sc-composer/src/extract/raw.rs | 42, 103 |
| crates/sc-composer/src/extract/input_limits.rs | 11, 14 |
| crates/sc-composer/src/extract/structural.rs | 33, 155, 165, 199, 232, 260, 292 |
| crates/sc-composer/src/extract/xml_reject.rs | 46 |
| crates/sc-composer/src/extract/json.rs | 81, 83, 85, 92, 96, 120, 124 |
| crates/sc-composer/src/extract/mod.rs | 220, 224, 229, 237, 247, 253, 282, 298, 306, 316, 330, 339, 342, 483 |
| crates/sc-composer/src/extract/toml.rs | 68, 101, 105, 107, 114, 118, 130 |
| crates/sc-composer/src/extract/xml_prefix.rs | 31, 44, 54, 66, 78, 95 |
| crates/sc-composer/src/extract/xml_match.rs | 33, 62, 134, 194, 281 |
| crates/sc-composer/src/extract/raw_text.rs | 72 |
| crates/sc-composer/src/extract/xml_model.rs | 51, 98, 135, 140, 148, 153, 161, 180, 190, 196, 250 |
| crates/sc-composer/src/extract/pipeline.rs | 46 |
| crates/sc-composer/src/extract/yaml.rs | 104, 137, 250, 254 |
| crates/sc-composer/src/extract/error/rows.rs | 6, 10, 11, 12, 13, 14, 15, 16, 17, 24, 25, 26, 27, 28, 29, 30, 31, 38, 39, 40, 41, 42, 43, 44, 45, 52, 53, 54, 55, 56, 57, 60, 61, 66, 67, 73, 74, 79, 80, 86, 87, 92, 93, 94, 101, 102, 103, 110, 111, 112, 119, 120, 121 |
| crates/sc-composer/src/error/display.rs | 23 |
| crates/sc-composer/src/error/diagnostics.rs | 10, 13, 14, 15, 18, 21, 22, 41, 47 |
| crates/sc-composer/src/error/render.rs | 201 |
| crates/sc-composer/src/error/validation.rs | 29, 45, 54, 55, 57 |
| crates/sc-composer/src/validation/diagnostics.rs | 39, 64, 65, 99, 119, 134, 135, 172, 173, 184, 226, 227, 266, 267, 290, 292, 297, 360, 361 |
| crates/sc-composer/src/validation/required_paths.rs | 43, 44, 47, 48, 51, 52, 68, 113 |
