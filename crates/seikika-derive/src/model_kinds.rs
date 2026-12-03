//! Which kinds hold the portal's own model rather than the work (D01M8Y7GGW77FDT9PYVJ3GN129S).
//!
//! A portal describes itself through records: `seikika describe portal` sends `scorecard`, `rule`,
//! `kind`, `field`, `connector`, `rubric`, `track` and `campaign` records, and `seikika assess`
//! sends `assessment` records. A kind mapped from one of those holds that part of the model. This
//! is the one place that decides it: meta-standards are the scorecards that rate a model kind, and
//! reports mark both, so no reader has to guess from a kind's name.

use seikika_model::Manifest;
use serde::Serialize;
use std::collections::BTreeMap;

/// The part of a portal's own model a kind holds. `Assessment` comes first: a kind that takes
/// assessment records holds judgement whatever else feeds it, so judged rules still find it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelPart {
    Assessment,
    Scorecard,
    Rule,
    Kind,
    Field,
    Connector,
    Rubric,
    Track,
    Campaign,
}

impl ModelPart {
    /// The part a describer's record name carries, if any.
    fn of_record(record: &str) -> Option<Self> {
        Some(match record {
            "scorecard" => Self::Scorecard,
            "rule" => Self::Rule,
            "kind" => Self::Kind,
            "field" => Self::Field,
            "connector" => Self::Connector,
            "rubric" => Self::Rubric,
            "track" => Self::Track,
            "campaign" => Self::Campaign,
            _ => return None,
        })
    }

    /// The name reports write for this part.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Scorecard => "scorecard",
            Self::Rule => "rule",
            Self::Kind => "kind",
            Self::Field => "field",
            Self::Connector => "connector",
            Self::Rubric => "rubric",
            Self::Track => "track",
            Self::Campaign => "campaign",
            Self::Assessment => "assessment",
        }
    }
}

/// Each kind that holds part of the portal's own model, with that part.
///
/// `assessment` records count from any connector. The describer's record names are common words
/// (a `connector` record can be a connector crate), so they count only from a connector that also
/// sends `scorecard` records: the one running `describe portal`. A kind mapped from several parts
/// takes the first in [`ModelPart`] order.
pub fn model_kinds(m: &Manifest) -> BTreeMap<&str, ModelPart> {
    let describers: Vec<&str> = m
        .kinds
        .iter()
        .flat_map(|k| &k.map)
        .filter(|r| r.from_parts().1 == "scorecard")
        .map(|r| r.from_parts().0)
        .collect();
    m.kinds
        .iter()
        .filter_map(|k| {
            k.map
                .iter()
                .filter_map(|r| {
                    let (conn, rec) = r.from_parts();
                    if rec == "assessment" {
                        Some(ModelPart::Assessment)
                    } else if describers.contains(&conn) {
                        ModelPart::of_record(rec)
                    } else {
                        None
                    }
                })
                .min()
                .map(|part| (k.name.as_str(), part))
        })
        .collect()
}

/// Whether a scorecard on `kind` is a meta-standard: it rates part of the portal's own model.
pub fn is_meta_kind(model: &BTreeMap<&str, ModelPart>, kind: &str) -> bool {
    model.contains_key(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(yaml: &str) -> Manifest {
        serde_norway::from_str(yaml).unwrap()
    }

    #[test]
    fn describer_records_and_assessments_mark_model_kinds() {
        let m = manifest(
            r"
apiVersion: seikika.com/v1alpha1
portal: {name: p, owner: group:a, seikika: '>=0.1'}
kinds:
  - {name: Standard, identityFrom: [c], sources: {default: [c]}, fields: {}, map: [{from: meta/scorecard, id: x, set: '{}'}]}
  - {name: Program, identityFrom: [c], sources: {default: [c]}, fields: {}, map: [{from: meta/campaign, id: x, set: '{}'}]}
  - {name: Judgement, identityFrom: [c], sources: {default: [c]}, fields: {}, map: [{from: assess/assessment, id: x, set: '{}'}]}
  - {name: Crate, identityFrom: [c], sources: {default: [c]}, fields: {}, map: [{from: cargo/connector, id: x, set: '{}'}]}
  - {name: Service, identityFrom: [c], sources: {default: [c]}, fields: {}, map: [{from: github/repo, id: x, set: '{}'}]}
  - name: Review
    identityFrom: [c]
    sources: {default: [c]}
    fields: {}
    map: [{from: meta/scorecard, id: x, set: '{}'}, {from: assess/assessment, id: x, set: '{}'}]
",
        );
        let parts = model_kinds(&m);
        assert_eq!(parts.get("Standard"), Some(&ModelPart::Scorecard));
        assert_eq!(parts.get("Program"), Some(&ModelPart::Campaign));
        assert_eq!(parts.get("Judgement"), Some(&ModelPart::Assessment));
        // A `connector` record from a connector that sends no scorecards is ordinary work.
        assert_eq!(parts.get("Crate"), None);
        assert_eq!(parts.get("Service"), None);
        // A kind fed by assessments and by the describer holds judgement first.
        assert_eq!(parts.get("Review"), Some(&ModelPart::Assessment));
        assert!(is_meta_kind(&parts, "Program"));
        assert!(!is_meta_kind(&parts, "Service"));
    }
}
