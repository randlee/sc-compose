pub(super) const STARTER_TEMPLATES_RELATIVE_PATH: &str = "reports/templates";
pub(super) const STARTER_SMOKE_DIR_RELATIVE_PATH: &str = "reports/smoke";
pub(super) const STARTER_SMOKE_OUTPUT_DIR_RELATIVE_PATH: &str = "reports/latest/smoke";
pub(super) const STARTER_SMOKE_FIXTURE_RELATIVE_PATH: &str =
    "reports/smoke/reference-template.html.j2";
pub(super) const STARTER_SMOKE_VARS_RELATIVE_PATH: &str = "reports/smoke/sample-vars.json";
pub(super) const SMOKE_ENTRYPOINT_RELATIVE_PATH: &str = "reports/latest/smoke/index.html";

pub(super) const STARTER_REPORTS_TOML: &str = include_str!("../../assets/scaffold/reports.toml");

pub(super) const STARTER_SMOKE_TEMPLATE: &str =
    include_str!("../../assets/scaffold/reference-template.html.j2");

pub(super) const STARTER_SMOKE_VARS: &str = include_str!("../../assets/scaffold/sample-vars.json");

pub(super) const SCAFFOLD_DIRECTORIES: [&str; 5] = [
    super::output::LATEST_ROOT_RELATIVE_PATH,
    super::output::ARCHIVE_ROOT_RELATIVE_PATH,
    STARTER_TEMPLATES_RELATIVE_PATH,
    STARTER_SMOKE_DIR_RELATIVE_PATH,
    STARTER_SMOKE_OUTPUT_DIR_RELATIVE_PATH,
];
pub(super) const SCAFFOLD_FILES: [(&str, &str); 3] = [
    (
        super::catalog::REPORT_CATALOG_RELATIVE_PATH,
        STARTER_REPORTS_TOML,
    ),
    (STARTER_SMOKE_FIXTURE_RELATIVE_PATH, STARTER_SMOKE_TEMPLATE),
    (STARTER_SMOKE_VARS_RELATIVE_PATH, STARTER_SMOKE_VARS),
];
