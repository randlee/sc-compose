//! Shared all-pass request contract.
use crate::messages::ALL_REQUIRES_EXACTLY;
use crate::{ComposeError, ComposeRequest, Diagnostic, DiagnosticSeverity, ExpandedTemplate};

pub(crate) fn check(
    policy: Option<&crate::MultiPassPolicy>,
    request: &ComposeRequest,
    expanded: &ExpandedTemplate,
    path: &std::path::Path,
    render: bool,
) -> Result<Option<Diagnostic>, ComposeError> {
    if policy.is_none() {
        return Ok(None);
    }
    let count = expanded.root_passes(&[path]).len();
    if count <= 1 {
        return Ok(Some(Diagnostic::new(
            DiagnosticSeverity::Warning,
            crate::codes::WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK,
            crate::codes::warn_config_single_pass_all_fallback().message(),
        )));
    }
    if render && request.policy.passes.len() != count {
        return Err(crate::codes::err_config_parse(sc_error::fill(
            ALL_REQUIRES_EXACTLY,
            &[&count, &request.policy.passes.len()],
        )));
    }
    Ok(None)
}

impl crate::MultiPassPolicy {
    /// Resolve root headers and bind rows in their declared order.
    ///
    /// # Errors
    /// Returns an error if the template cannot be resolved, expanded, or bound.
    pub fn bind_resolved(
        &self,
        request: &ComposeRequest,
        observer: &mut dyn crate::CompositionObserver,
    ) -> Result<ComposeRequest, ComposeError> {
        if self.0.iter().all(|(number, _)| number.is_some()) {
            return self.bind(request, &[]);
        }
        let (resolved, expanded) = crate::preflight::resolve_and_expand(request, observer, None)?;
        self.bind(
            request,
            expanded.template.root_passes(&[&resolved.resolved_path]),
        )
    }

    /// Bind ordered rows without emitting all-pass warnings.
    /// Rows without an explicit number use the matching expanded header.
    /// # Errors
    /// Returns `ERR_CONFIG_PARSE` if an explicit number exceeds the supported range.
    pub fn bind(
        &self,
        request: &ComposeRequest,
        headers: &[crate::Frontmatter],
    ) -> Result<ComposeRequest, ComposeError> {
        let mut prepared = request.clone();
        prepared.policy.passes.clear();
        for (index, (number, row)) in self.0.iter().enumerate() {
            let mut pass = row.clone();
            pass.pass_number = match number {
                Some(number) => u8::try_from(*number).map_err(|error| {
                    crate::codes::err_config_parse(crate::messages::INVALID_PASS_NUMBER)
                        .with_source(error)
                })?,
                None => headers.get(index).map_or_else(
                    crate::types::default_pass_number,
                    crate::Frontmatter::pass_number,
                ),
            };
            prepared.vars_input.extend(pass.defaults.clone());
            prepared.policy.passes.push(pass);
        }
        Ok(prepared)
    }
}
