pub(super) const BASE_REPORT_TEMPLATE_NAME: &str = "base/report.html.j2";
pub(super) const DIAGRAM_REPORT_TEMPLATE_NAME: &str = "diagram/report.html.j2";
pub(super) const BASE_REPORT_TEMPLATE_TEXT: &str =
    include_str!("../../assets/reports/templates/base/report.html.j2");
pub(super) const DIAGRAM_REPORT_TEMPLATE_TEXT: &str =
    include_str!("../../assets/reports/templates/diagram/report.html.j2");

pub(super) const TEMPLATES: [(&str, &str); 2] = [
    (BASE_REPORT_TEMPLATE_NAME, BASE_REPORT_TEMPLATE_TEXT),
    (DIAGRAM_REPORT_TEMPLATE_NAME, DIAGRAM_REPORT_TEMPLATE_TEXT),
];
pub(super) const FAMILIES: [(&str, &str); 9] = [
    ("lint", BASE_REPORT_TEMPLATE_NAME),
    ("test", BASE_REPORT_TEMPLATE_NAME),
    ("smoke", BASE_REPORT_TEMPLATE_NAME),
    ("public_api", BASE_REPORT_TEMPLATE_NAME),
    ("cli", BASE_REPORT_TEMPLATE_NAME),
    ("icd", BASE_REPORT_TEMPLATE_NAME),
    ("diagram", DIAGRAM_REPORT_TEMPLATE_NAME),
    ("state_machine", DIAGRAM_REPORT_TEMPLATE_NAME),
    ("sql_query", DIAGRAM_REPORT_TEMPLATE_NAME),
];
