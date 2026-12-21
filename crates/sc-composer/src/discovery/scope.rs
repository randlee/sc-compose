pub(super) fn parse_bare_for_loop_over(expression: &str, variable: &str) -> bool {
    let Some(remainder) = expression.strip_prefix("for ") else {
        return false;
    };
    let Some((_binding, iterable)) = remainder.split_once(" in ") else {
        return false;
    };
    let iterable = iterable.trim();
    iterable == variable && crate::template_scanner::is_identifier(iterable)
}
