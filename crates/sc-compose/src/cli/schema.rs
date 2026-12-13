use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};

pub(crate) use crate::commands::reports::{
    ReportCatalogArgs, ReportRenderManyArgs, ReportsArgs, ReportsSubcommand,
};

#[derive(Debug, clap::Parser)]
#[command(name = "sc-compose")]
#[command(version)]
#[command(about = "Standalone template composition CLI")]
#[command(disable_help_subcommand = true)]
#[command(
    after_help = "Detailed feature manuals ship with this CLI — run `sc-compose help` (or `sc-compose help <topic>`) to read them, starting from the exit-code contract."
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
    #[arg(skip)]
    pub(crate) pass_inputs: super::PassGroups,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    #[command(about = "Export the CLI reference model")]
    Reference(ReferenceArgs),
    #[command(about = "Run an allowlisted sc-lint target and write its report")]
    Lint(ScLintArgs),
    #[command(about = "Show a feature manual, or list available manual topics")]
    Help(HelpArgs),
    #[command(about = "Render a template or resolved profile")]
    Render(RenderArgs),
    #[command(about = "Resolve a profile name to a concrete template path")]
    Resolve(ResolveArgs),
    #[command(about = "Validate templates without rendering output")]
    Validate(ValidateArgs),
    #[command(about = "Verify deployed output matches a rendered template")]
    Verify(VerifyArgs),
    #[command(about = "Extract variables from a known template and rendered output")]
    Extract(ExtractArgs),
    #[command(name = "template-init")]
    #[command(about = "Convert a concrete file into a template using pass-scoped replacements")]
    TemplateInit(TemplateInitArgs),
    #[command(name = "frontmatter-init")]
    #[command(about = "Insert minimal frontmatter for referenced variables")]
    FrontmatterInit(FrontmatterInitArgs),
    #[command(about = "Bootstrap a workspace for composed outputs")]
    Init(InitArgs),
    #[command(name = "observability-health")]
    #[command(about = "Report process-local logging health")]
    ObservabilityHealth(ObservabilityHealthArgs),
    #[command(about = "List or render bundled example templates")]
    Examples(ExamplesArgs),
    #[command(about = "List, add, or render user template packs")]
    Templates(TemplatesArgs),
    #[command(about = "Initialize and run shared report scaffolds")]
    Reports(ReportsArgs),
    #[command(about = "Render, validate, preview, or persist a Beads formula request")]
    Bead(BeadArgs),
    #[command(hide = true, name = "report-render-many")]
    ReportRenderMany(ReportRenderManyArgs),
    #[command(hide = true, name = "report-catalog")]
    ReportCatalog(ReportCatalogArgs),
}

#[derive(Debug, Clone, Args)]
pub(crate) struct ReferenceArgs {
    #[arg(
        long,
        help = "Emit the reference model in the diagnostic JSON envelope"
    )]
    pub(crate) json: bool,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct BeadArgs {
    #[command(subcommand)]
    pub(crate) command: BeadSubcommand,
}

#[derive(Debug, Clone, Subcommand)]
pub(crate) enum BeadSubcommand {
    #[command(about = "Render a Beads formula request without invoking bd")]
    Render(BeadRequestArgs),
    #[command(about = "Render and validate a Beads formula request")]
    Validate(BeadRequestArgs),
    #[command(about = "Render, validate, and preview a Beads formula pour")]
    PreviewPour(BeadPourArgs),
    #[command(about = "Render, validate, and preview Beads graph attachment")]
    PreviewAttach(BeadRequestArgs),
    #[command(
        about = "Render, validate, and persist an authorized Beads formula pour",
        long_about = "Render, validate, and persist an authorized Beads formula pour. For revision guidance, run sc-compose help repour and sc-compose help repour-strategy."
    )]
    Pour(BeadPourArgs),
    #[command(about = "Render, validate, and persist authorized Beads graph attachment")]
    Attach(BeadRequestArgs),
    #[command(
        about = "Converge the beads of an earlier pour onto its updated plan",
        long_about = "Converge an earlier graph onto its updated plan. For details, run sc-compose help repour and sc-compose help repour-strategy."
    )]
    Repour(BeadRevisionArgs),
}

#[derive(Debug, Clone)]
pub(crate) enum ParsedBeadRoot {
    Valid(sc_composer_beads::BeadId),
    Invalid(String),
}

impl ParsedBeadRoot {
    pub(crate) fn get(
        &self,
    ) -> Result<&sc_composer_beads::BeadId, sc_composer_beads::BeadComposeError> {
        match self {
            Self::Valid(id) => Ok(id),
            Self::Invalid(value) => Err(sc_composer_beads::BeadComposeError::GraphIdInvalid {
                field: sc_composer_beads::GraphIdField::Bead,
                value: value.clone(),
            }),
        }
    }
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "clap value parsers require a Result; invalid ids retain the typed diagnostic"
)]
fn parse_bead_root(value: &str) -> Result<ParsedBeadRoot, std::convert::Infallible> {
    Ok(match sc_composer_beads::BeadId::new(value) {
        Ok(id) => ParsedBeadRoot::Valid(id),
        Err(_) => ParsedBeadRoot::Invalid(value.to_owned()),
    })
}

#[derive(Debug, Clone, Args)]
pub(crate) struct BeadPourArgs {
    #[command(flatten)]
    pub(crate) request: BeadRequestArgs,
    #[arg(long, value_name = "BEAD_ID", value_parser = parse_bead_root, help = "Existing pour root to compare")]
    pub(crate) root: Option<ParsedBeadRoot>,
    #[arg(long, help = "Preview graph changes without writing beads")]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct BeadRevisionArgs {
    #[command(flatten)]
    pub(crate) request: BeadRequestArgs,
    #[arg(
        long,
        value_name = "BEAD_ID",
        value_parser = parse_bead_root,
        help = "Existing pour root to compare or revise"
    )]
    pub(crate) root: Option<ParsedBeadRoot>,
    #[arg(long, help = "Preview graph changes without writing beads")]
    pub(crate) dry_run: bool,
    #[arg(
        long,
        help = "Allow repour when database changes are uncommitted or unknown"
    )]
    pub(crate) allow_uncommitted: bool,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct BeadRequestArgs {
    #[arg(
        long,
        value_name = "JSON",
        required_unless_present = "formula",
        conflicts_with_all = ["formula", "vars"],
        help = "Complete sc-compose/beads/v1 request file"
    )]
    pub(crate) request: Option<PathBuf>,
    #[arg(
        value_name = "FORMULA",
        help = "Formula template path or registry name for direct pour"
    )]
    pub(crate) formula: Option<String>,
    #[arg(long = "var", value_parser = super::parse_var, action = clap::ArgAction::Append, help = "Supply a direct pour variable as key=value")]
    pub(crate) vars: Vec<(String, String)>,
    #[arg(
        long,
        value_enum,
        default_value = "sc-compose",
        help = "Choose the formula renderer"
    )]
    pub(crate) render_by: BeadRenderByArg,
    #[arg(long, help = "Enable schema-scoped undeclared-variable validation")]
    pub(crate) strict: bool,
    #[arg(
        long,
        help = "Emit the Beads receipt in the standard diagnostic JSON envelope"
    )]
    pub(crate) json: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum BeadRenderByArg {
    ScCompose,
    Bd,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct HelpArgs {
    #[arg(
        value_name = "TOPIC",
        conflicts_with = "list",
        help = "Manual topic to display"
    )]
    pub(crate) topic: Option<String>,
    #[arg(long, conflicts_with = "topic", help = "List available manual topics")]
    pub(crate) list: bool,
    #[arg(long, help = "Emit the manual response as a diagnostic JSON envelope")]
    pub(crate) json: bool,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct ScLintArgs {
    #[arg(long, default_value = "full", help = "Allowlisted sc-lint target")]
    pub(crate) target: String,
    #[arg(long, default_value = ".", help = "Repository root passed to sc-lint")]
    pub(crate) root: PathBuf,
    #[arg(long, help = "Emit the sc-lint envelope as machine-readable JSON")]
    pub(crate) json: bool,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct InputArgs {
    #[arg(
        long = "var",
        value_parser = super::parse_var,
        action = clap::ArgAction::Append,
        help = "Provide one explicit input variable as key=value"
    )]
    pub(crate) vars: Vec<(String, String)>,
    #[arg(
        long = "var-file",
        action = clap::ArgAction::Append,
        help = "Load input variables from a JSON or YAML object file"
    )]
    pub(crate) var_file: Vec<String>,
    #[arg(
        long,
        help = "Absorb environment variables that match the given prefix"
    )]
    pub(crate) env_prefix: Option<String>,
    #[arg(long, help = "Treat undeclared referenced variables as errors")]
    pub(crate) strict: bool,
    #[arg(
        long,
        value_enum,
        default_value = "ignore",
        help = "Control how extra caller-provided and referenced-but-unbound variables are reported"
    )]
    pub(crate) unknown_var_mode: UnknownVarMode,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct CommonArgs {
    #[arg(
        long,
        value_enum,
        default_value = "file",
        help = "Choose file or profile resolution mode"
    )]
    pub(crate) mode: Mode,
    #[arg(
        long,
        value_enum,
        default_value = "agent",
        help = "Choose the profile kind in profile mode"
    )]
    pub(crate) kind: Kind,
    #[arg(long, help = "Profile name in profile mode")]
    pub(crate) agent: Option<String>,
    #[arg(long, alias = "agent-type", help = "Alias for --agent")]
    pub(crate) agent_type: Option<String>,
    #[arg(
        long,
        alias = "ai",
        value_enum,
        help = "Optional runtime selector in profile mode"
    )]
    pub(crate) runtime: Option<Ai>,
    #[command(flatten)]
    pub(crate) input: InputArgs,
    #[arg(
        long,
        default_value = ".",
        help = "Workspace root for resolution and confinement"
    )]
    pub(crate) root: PathBuf,
    #[arg(long, help = "Template path in file mode")]
    pub(crate) file: Option<PathBuf>,
    #[arg(
        long,
        value_enum,
        help = "Select JSON interpolation mode; default is auto unless frontmatter declares one"
    )]
    pub(crate) json_escape_mode: Option<JsonEscapeModeArg>,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum JsonEscapeModeArg {
    /// Render complete JSON values, including string quotes.
    Auto,
    /// Preserve manually quoted JSON string placeholders safely.
    Legacy,
}

impl From<JsonEscapeModeArg> for sc_composer::JsonEscapeMode {
    fn from(value: JsonEscapeModeArg) -> Self {
        match value {
            JsonEscapeModeArg::Auto => Self::Auto,
            JsonEscapeModeArg::Legacy => Self::Legacy,
        }
    }
}

#[derive(Debug, Clone, Args, Default)]
pub(crate) struct RenderBehaviorArgs {
    #[arg(
        long,
        help = "Write rendered output to the given path instead of stdout"
    )]
    pub(crate) output: Option<PathBuf>,
    #[arg(long, conflicts_with_all = ["output", "dry_run"], help = "Append one rendered JSON object to a JSON Lines file")]
    pub(crate) append: Option<PathBuf>,
    #[arg(long, help = "Append a guidance block after the rendered body")]
    pub(crate) guidance: Option<String>,
    #[arg(long, help = "Read the guidance block from a file or stdin")]
    pub(crate) guidance_file: Option<String>,
    #[arg(
        long,
        help = "Append a user prompt block after the rendered body and guidance"
    )]
    pub(crate) prompt: Option<String>,
    #[arg(long, help = "Read the user prompt block from a file or stdin")]
    pub(crate) prompt_file: Option<String>,
    #[arg(long, help = "Emit machine-readable JSON output")]
    pub(crate) json: bool,
    #[arg(long, help = "Report the derived output target without writing files")]
    pub(crate) dry_run: bool,
    #[arg(
        long,
        help = "Check rendered output before emitting stdout or writing a file"
    )]
    pub(crate) check_render: bool,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct ResolveArgs {
    #[command(flatten)]
    pub(crate) common: CommonArgs,
    #[arg(long)]
    pub(crate) json: bool,
}

#[derive(Debug, Clone, Args)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "CLI flags are independent user-facing switches"
)]
pub(crate) struct ValidateArgs {
    #[arg(long = "pass", hide = true, action = clap::ArgAction::Append)]
    pub(crate) pass: Vec<u8>,
    #[command(flatten)]
    pub(crate) common: CommonArgs,
    #[arg(long, help = "Validate all stacked template passes")]
    pub(crate) all: bool,
    #[arg(
        long,
        help = "Report redundant filter chains and other lint findings with source locations"
    )]
    pub(crate) lint: bool,
    #[arg(
        long,
        help = "Render in memory and check the exact output without emitting a body or file"
    )]
    pub(crate) check_render: bool,
    #[arg(long)]
    pub(crate) json: bool,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct RenderArgs {
    #[arg(long = "pass", hide = true, action = clap::ArgAction::Append)]
    pub(crate) pass: Vec<u8>,
    #[command(flatten)]
    pub(crate) common: CommonArgs,
    #[arg(long, help = "Render all stacked template passes")]
    pub(crate) all: bool,
    #[arg(
        long = "brace-count",
        value_parser = clap::value_parser!(u8).range(2..),
        conflicts_with_all = ["all", "variable_delimiters"],
        help = "Render with custom brace-count delimiters (for example 3 => {{{ }}})"
    )]
    pub(crate) brace_count: Option<u8>,
    #[arg(
        long = "variable-delimiters",
        num_args = 2,
        value_names = ["OPEN", "CLOSE"],
        conflicts_with_all = ["all", "brace_count"],
        help = "Render with explicit variable delimiters"
    )]
    pub(crate) variable_delimiters: Option<Vec<String>>,
    #[command(flatten)]
    pub(crate) render: RenderBehaviorArgs,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct VerifyArgs {
    #[arg(long = "pass", hide = true, action = clap::ArgAction::Append)]
    pub(crate) pass: Vec<u8>,
    #[command(flatten)]
    pub(crate) common: CommonArgs,
    #[arg(long, help = "Template path in file mode")]
    pub(crate) against: Option<PathBuf>,
    #[arg(long, help = "Verify all stacked template passes")]
    pub(crate) all: bool,
    #[arg(long, help = "Suppress diff output when drift is detected")]
    pub(crate) quiet: bool,
    #[arg(
        long = "builtin-var",
        value_parser = super::parse_var,
        action = clap::ArgAction::Append,
        help = "Override one builtin variable as key=value for deterministic verification"
    )]
    pub(crate) builtin_vars: Vec<(String, String)>,
    #[arg(long, help = "Emit machine-readable JSON output")]
    pub(crate) json: bool,
    #[arg(help = "Concrete deployed file to compare against")]
    pub(crate) deployed: PathBuf,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct ExtractArgs {
    #[arg(value_name = "TEMPLATE", help = "Known template file (required)")]
    pub(crate) template: PathBuf,
    #[arg(value_name = "RENDERED", help = "Rendered output file (required)")]
    pub(crate) rendered: PathBuf,
    #[arg(
        long,
        value_enum,
        default_value = "xml",
        help = "Rendered format: xml, json, yaml, toml, or raw known-template text"
    )]
    pub(crate) format: ExtractFormatArg,
    #[arg(
        long,
        value_name = "NAME",
        action = clap::ArgAction::Append,
        help = "Only recover this variable; repeat for multiple names"
    )]
    pub(crate) include: Vec<String>,
    #[arg(
        long,
        value_name = "NAME",
        action = clap::ArgAction::Append,
        help = "Exclude this variable; repeat for multiple names"
    )]
    pub(crate) exclude: Vec<String>,
    #[arg(
        long,
        help = "Emit machine-readable JSON output (format is XML by default)"
    )]
    pub(crate) json: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum ExtractFormatArg {
    Xml,
    Json,
    Yaml,
    Toml,
    Raw,
}

impl ExtractFormatArg {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Xml => "xml",
            Self::Json => "json",
            Self::Yaml => "yaml",
            Self::Toml => "toml",
            Self::Raw => "raw",
        }
    }
}

impl From<ExtractFormatArg> for sc_composer::ExtractFormat {
    fn from(format: ExtractFormatArg) -> Self {
        match format {
            ExtractFormatArg::Xml => Self::Xml,
            ExtractFormatArg::Json => Self::Json,
            ExtractFormatArg::Yaml => Self::Yaml,
            ExtractFormatArg::Toml => Self::Toml,
            ExtractFormatArg::Raw => Self::Raw,
        }
    }
}

#[derive(Debug, Clone, Args)]
pub(crate) struct TemplateInitArgs {
    #[arg(long = "pass", hide = true, action = clap::ArgAction::Append)]
    pub(crate) pass: Vec<u8>,
    #[arg(long = "var", hide = true, value_parser = super::parse_var, action = clap::ArgAction::Append)]
    pub(crate) vars: Vec<(String, String)>,
    #[arg(long = "var-file", hide = true, action = clap::ArgAction::Append)]
    pub(crate) var_file: Vec<String>,
    #[arg(help = "Concrete file to convert into a template")]
    pub(crate) file: PathBuf,
    #[arg(long)]
    pub(crate) force: bool,
    #[arg(long)]
    pub(crate) json: bool,
    #[arg(long)]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct FrontmatterInitArgs {
    #[arg(long)]
    pub(crate) file: PathBuf,
    #[arg(long)]
    pub(crate) force: bool,
    #[arg(long)]
    pub(crate) json: bool,
    #[arg(long)]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct InitArgs {
    #[arg(long, default_value = ".")]
    pub(crate) root: PathBuf,
    #[arg(long)]
    pub(crate) json: bool,
    #[arg(long)]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct ObservabilityHealthArgs {
    #[arg(long)]
    pub(crate) json: bool,
}

#[derive(Debug, Clone, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub(crate) struct ExamplesArgs {
    #[command(subcommand)]
    pub(crate) command: Option<ExamplesSubcommand>,
    #[arg(index = 1, help = "Bundled example pack name to render")]
    pub(crate) name: Option<String>,
    #[command(flatten)]
    pub(crate) input: InputArgs,
    #[command(flatten)]
    pub(crate) render: RenderBehaviorArgs,
}

#[derive(Debug, Clone, Subcommand)]
pub(crate) enum ExamplesSubcommand {
    #[command(about = "List bundled example packs")]
    List(ListArgs),
}

#[derive(Debug, Clone, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub(crate) struct TemplatesArgs {
    #[command(subcommand)]
    pub(crate) command: Option<TemplatesSubcommand>,
    #[arg(index = 1, help = "User template pack name to render")]
    pub(crate) name: Option<String>,
    #[command(flatten)]
    pub(crate) input: InputArgs,
    #[command(flatten)]
    pub(crate) render: RenderBehaviorArgs,
}

#[derive(Debug, Clone, Subcommand)]
pub(crate) enum TemplatesSubcommand {
    #[command(about = "List user template packs")]
    List(ListArgs),
    #[command(about = "Import a file or directory as one user template pack")]
    Add(TemplatesAddArgs),
}

#[derive(Debug, Clone, Args)]
pub(crate) struct ListArgs {
    #[arg(long, help = "Emit machine-readable JSON output")]
    pub(crate) json: bool,
}

#[derive(Debug, Clone, Args)]
pub(crate) struct TemplatesAddArgs {
    /// Source file or directory to import as one template pack.
    pub(crate) src: PathBuf,
    /// Optional pack name override.
    pub(crate) name: Option<String>,
    #[arg(long, help = "Emit machine-readable JSON output")]
    pub(crate) json: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum Mode {
    Profile,
    File,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum Kind {
    Agent,
    Command,
    Skill,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum Ai {
    Claude,
    Hermes,
    Codex,
    Gemini,
    Opencode,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum UnknownVarMode {
    Error,
    Warn,
    Ignore,
}
