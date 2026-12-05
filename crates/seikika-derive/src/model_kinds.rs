//! Which kinds hold the portal's own model rather than the work (D01M91JBXQ58ZQ5ECCKPE4DJB9W).
//!
//! The core declares the reserved model kinds in every portal (`seikika_model::reserved`) and feeds
//! them itself: `seikika describe portal` sends `portal`, `scorecard`, `rule`, `kind`, `field`,
//! `connector`, `rubric`, `track` and `campaign` records, and the portal's assessment files send
//! `assessment` records. A kind holds part of the model when it is one of those declarations, by
//! name, so no reader has to guess from what feeds a kind. Meta-standards are the scorecards that
//! rate a model kind, and reports mark both.

use seikika_model::Manifest;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// The part of a portal's own model a kind holds. `Assessment` comes first: a kind that takes
/// assessment records holds judgement whatever else feeds it, so judged rules still find it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelPart {
    Assessment,
    /// The root of the standards graph: one record per portal that rolls up the rest.
    Portal,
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
    /// The part a reserved kind holds, by its name.
    fn of_kind(name: &str) -> Option<Self> {
        Some(match name {
            "Portal" => Self::Portal,
            "Scorecard" => Self::Scorecard,
            "Rule" => Self::Rule,
            "Kind" => Self::Kind,
            "Field" => Self::Field,
            "PortalConnector" => Self::Connector,
            "Rubric" => Self::Rubric,
            "Track" => Self::Track,
            "Campaign" => Self::Campaign,
            "Assessment" => Self::Assessment,
            _ => return None,
        })
    }

    /// The name reports write for this part.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Portal => "portal",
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

/// Each reserved model kind the manifest declares, with its part.
fn fed_parts(m: &Manifest) -> impl Iterator<Item = (&str, ModelPart)> {
    m.kinds
        .iter()
        .filter(|k| k.reserved)
        .filter_map(|k| ModelPart::of_kind(&k.name).map(|p| (k.name.as_str(), p)))
}

/// Each kind that holds part of the portal's own model, with that part.
pub fn model_kinds(m: &Manifest) -> BTreeMap<&str, ModelPart> {
    let mut out: BTreeMap<&str, ModelPart> = BTreeMap::new();
    for (kind, part) in fed_parts(m) {
        out.entry(kind)
            .and_modify(|p| *p = (*p).min(part))
            .or_insert(part);
    }
    out
}

/// The kinds that hold each part of the model. The standards graph counts its nodes by part from
/// this.
pub fn model_families(m: &Manifest) -> BTreeMap<ModelPart, BTreeSet<&str>> {
    let mut out: BTreeMap<ModelPart, BTreeSet<&str>> = BTreeMap::new();
    for (kind, part) in fed_parts(m) {
        out.entry(part).or_default().insert(kind);
    }
    out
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
    fn reserved_declarations_mark_model_kinds() {
        let m = manifest(
            r"
apiVersion: seikika.com/v1alpha1
portal: {name: p, owner: group:a, seikika: '>=0.1'}
kinds:
  - {name: Scorecard, reserved: true, identityFrom: [c], sources: {default: [c]}, fields: {}}
  - {name: PortalConnector, reserved: true, identityFrom: [c], sources: {default: [c]}, fields: {}}
  - {name: Assessment, reserved: true, identityFrom: [c], sources: {default: [c]}, fields: {}}
  - {name: Crate, identityFrom: [c], sources: {default: [c]}, fields: {}, map: [{from: meta/scorecard, id: x, set: '{}'}]}
  - {name: Campaign, identityFrom: [c], sources: {default: [c]}, fields: {}}
",
        );
        let parts = model_kinds(&m);
        assert_eq!(parts.get("Scorecard"), Some(&ModelPart::Scorecard));
        assert_eq!(parts.get("PortalConnector"), Some(&ModelPart::Connector));
        assert_eq!(parts.get("Assessment"), Some(&ModelPart::Assessment));
        // What feeds a kind doesn't make it part of the model, and neither does a reserved name
        // on a kind the core didn't declare (validate reports that one).
        assert_eq!(parts.get("Crate"), None);
        assert_eq!(parts.get("Campaign"), None);
        assert!(is_meta_kind(&parts, "Scorecard"));
        assert!(!is_meta_kind(&parts, "Crate"));
        let families = model_families(&m);
        assert!(families[&ModelPart::Assessment].contains("Assessment"));
    }
}
