//! Data-only inventory parsers for Dependency Radar.
//! Format parsers are added incrementally starting in step 04 (npm v3).

pub fn supported_formats() -> &'static [&'static str] {
    &[]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_reports_no_formats_yet() {
        assert!(supported_formats().is_empty());
    }
}
