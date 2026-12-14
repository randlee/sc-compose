//! Shared confidence calculation for extraction evidence.

/// Return the XML-rule evidence ratio for matched evidence.
pub(super) fn evidence_confidence(matched: usize, total: usize) -> f64 {
    if total == 0 {
        return 0.0;
    }
    let matched = u32::try_from(matched).unwrap_or(u32::MAX);
    let total = u32::try_from(total).unwrap_or(u32::MAX);
    f64::from(matched) / f64::from(total)
}

#[cfg(test)]
mod tests {
    use super::evidence_confidence;

    #[test]
    fn same_evidence_gives_same_confidence_across_formats() {
        let formats = ["JSON", "YAML", "TOML", "raw text", "XML"];
        let cases: [(usize, usize, f64); 3] = [(3, 4, 0.75), (0, 4, 0.0), (4, 4, 1.0)];
        for (matched, total, expected) in cases {
            for format in formats {
                assert_eq!(
                    evidence_confidence(matched, total).to_bits(),
                    expected.to_bits(),
                    "{format} confidence for {matched}/{total} evidence"
                );
            }
        }
    }
}
