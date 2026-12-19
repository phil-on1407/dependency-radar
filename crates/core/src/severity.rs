//! Keep the original vector as evidence. Derive only the CVSS base score,
//! including when reading old protocol-v1 snapshots with a vector but no score.
use crate::SeverityValue;
use polycvss::Vector;
use serde::{Deserialize, Deserializer};

fn score_for(scheme: &str, raw: &str) -> Option<f64> {
    let raw = raw.trim();
    if raw.len() > 1024 || !raw.is_ascii() {
        return None;
    }
    if let Ok(n) = raw.parse::<f64>() {
        return (0.0..=10.0).contains(&n).then_some(n);
    }
    let vector = raw.parse::<Vector>().ok()?;
    match (scheme, raw.split('/').next()?) {
        ("CVSS_V3", "CVSS:3.0" | "CVSS:3.1") => Some(vector.base_score().into()),
        ("CVSS_V4", "CVSS:4.0") => {
            // V4 calculates with all supplied metrics. Exclude optional threat,
            // environmental and supplemental metrics for a comparable CVSS-B.
            let base = raw
                .split('/')
                .filter(|field| {
                    matches!(
                        field.split(':').next(),
                        Some(
                            "CVSS"
                                | "AV"
                                | "AC"
                                | "AT"
                                | "PR"
                                | "UI"
                                | "VC"
                                | "VI"
                                | "VA"
                                | "SC"
                                | "SI"
                                | "SA"
                        )
                    )
                })
                .collect::<Vec<_>>()
                .join("/");
            Some(base.parse::<Vector>().ok()?.base_score().into())
        }
        _ => None,
    }
}

impl SeverityValue {
    pub fn from_osv(scheme: String, raw: String) -> Self {
        let score = score_for(&scheme, &raw);
        Self::Known {
            scheme,
            score,
            label: Some(raw),
        }
    }

    fn restore_score(&mut self) {
        if let Self::Known {
            scheme,
            score,
            label,
        } = self
        {
            if score.is_none_or(|n| !(0.0..=10.0).contains(&n)) {
                *score = label.as_deref().and_then(|raw| score_for(scheme, raw));
            }
        }
    }
}

pub(crate) fn read<'de, D: Deserializer<'de>>(d: D) -> Result<SeverityValue, D::Error> {
    let mut value = SeverityValue::deserialize(d)?;
    value.restore_score();
    Ok(value)
}

pub(crate) fn read_all<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<SeverityValue>, D::Error> {
    let mut values = Vec::<SeverityValue>::deserialize(d)?;
    for value in &mut values {
        value.restore_score();
    }
    Ok(values)
}
