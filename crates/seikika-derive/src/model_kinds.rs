//! Which kinds hold the portal's own model rather than the work (D01M91JBXQ58ZQ5ECCKPE4DJB9W).
//!
//! The core declares the reserved model kinds in every portal (`seikika_model::reserved`) and feeds
//! them itself: `seikika describe portal` sends `portal`, `scorecard`, `rule`, `kind`, `field`,
//! `connector`, `rubric`, `track` and `campaign` records, and the portal's assessment files send
//! `assessment` records. A kind holds part of the model when it is one of those declarations, by
//! name, so no reader has to guess from what feeds a kind. Meta-standards are the scorecards that
//! rate a model kind, and reports mark both.

use seikika_model::manifest::Scorecard;
use seikika_model::{KindRole, Manifest};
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

/// The kinds whose scorecards are meta-standards: every kind the core reserves (the model kinds,
/// and `Action`, `User` and `Group`, which say who may act on the portal), and the kinds that
/// declare `role: meta` because they hold records about the standards, such as a package's waivers
/// or findings (D01M99MSSYG6AVHB0KMES4WRTK9). A reserved kind the core declares `role: standard`,
/// such as `Language` or `Unit`, describes the work and is not meta (D01M9EKW8TNHM234TH7H35BRR3J).
pub fn meta_kinds(m: &Manifest) -> BTreeSet<&str> {
    m.kinds
        .iter()
        .filter(|k| match k.role {
            Some(KindRole::Meta) => true,
            Some(KindRole::Standard) => false,
            None => k.reserved,
        })
        .map(|k| k.name.as_str())
        .collect()
}

/// Whether a scorecard on `kind` is a meta-standard, given the portal's [`meta_kinds`].
pub fn is_meta_kind(meta: &BTreeSet<&str>, kind: &str) -> bool {
    meta.contains(kind)
}

/// Whether a kind-scoped card is a meta-standard, honoring its explicit role.
pub fn is_meta_card(meta: &BTreeSet<&str>, card: &Scorecard) -> bool {
    match card.role {
        Some(KindRole::Meta) => true,
        Some(KindRole::Standard) => false,
        None => is_meta_kind(meta, &card.kind),
    }
}

/// An explicit scorecard role takes precedence. Otherwise a shared standard belongs on the meta
/// side when every targeted kind is meta (D01M9G81BV4VF2JAF993WB1PPG1).
pub fn is_meta_scorecard(m: &Manifest, scorecard: &Scorecard, meta: &BTreeSet<&str>) -> bool {
    if scorecard.role.is_some() || scorecard.target_trait.is_none() {
        return is_meta_card(meta, scorecard);
    }
    let mut targets = m
        .kinds
        .iter()
        .filter(|kind| scorecard.targets_kind(kind))
        .peekable();
    targets.peek().is_some() && targets.all(|kind| is_meta_kind(meta, &kind.name))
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
        let meta = meta_kinds(&m);
        assert!(is_meta_kind(&meta, "Scorecard"));
        assert!(!is_meta_kind(&meta, "Crate"));
        let families = model_families(&m);
        assert!(families[&ModelPart::Assessment].contains("Assessment"));
    }

    #[test]
    fn role_meta_kinds_make_meta_standards() {
        let m = manifest(
            r"
apiVersion: seikika.com/v1alpha1
portal: {name: p, owner: group:a, seikika: '>=0.1'}
kinds:
  - {name: Scorecard, reserved: true, identityFrom: [c], sources: {default: [c]}, fields: {}}
  - {name: User, reserved: true, identityFrom: [c], sources: {default: [c]}, fields: {}}
  - {name: Waiver, role: meta, identityFrom: [c], sources: {default: [c]}, fields: {}}
  - {name: Crate, role: standard, identityFrom: [c], sources: {default: [c]}, fields: {}}
  - {name: Page, identityFrom: [c], sources: {default: [c]}, fields: {}}
",
        );
        let meta = meta_kinds(&m);
        assert!(is_meta_kind(&meta, "Scorecard"));
        assert!(is_meta_kind(&meta, "Waiver"));
        // Reserved kinds outside the model, such as `User`, hold the portal's access: meta too.
        assert!(is_meta_kind(&meta, "User"));
        assert_eq!(model_kinds(&m).get("User"), None);
        assert!(!is_meta_kind(&meta, "Crate"));
        assert!(!is_meta_kind(&meta, "Page"));
        // Declaring a role doesn't make a kind part of the model: it has no model part.
        assert_eq!(model_kinds(&m).get("Waiver"), None);
    }

    #[test]
    fn a_cards_own_role_wins_over_its_kinds() {
        let m = manifest(
            r"
apiVersion: seikika.com/v1alpha1
portal: {name: p, owner: group:a, seikika: '>=0.1'}
kinds:
  - {name: Waiver, role: meta, identityFrom: [c], sources: {default: [c]}, fields: {}}
  - {name: Language, role: standard, identityFrom: [c], sources: {default: [c]}, fields: {}}
scorecards:
  - {name: profiles, kind: Language, role: meta, owner: group:a, levels: [ok], rules: []}
  - {name: languages, kind: Language, owner: group:a, levels: [ok], rules: []}
  - {name: waivers, kind: Waiver, role: standard, owner: group:a, levels: [ok], rules: []}
  - {name: findings, kind: Waiver, owner: group:a, levels: [ok], rules: []}
",
        );
        let meta = meta_kinds(&m);
        let role = |name: &str| {
            is_meta_scorecard(
                &m,
                m.scorecards.iter().find(|c| c.name == name).unwrap(),
                &meta,
            )
        };
        // Declared on the card: it rates the portal's profiles, not the code, or the reverse.
        assert!(role("profiles"));
        assert!(!role("waivers"));
        // Undeclared: the kind decides.
        assert!(!role("languages"));
        assert!(role("findings"));
    }

    #[test]
    fn role_overrides_and_traits_share_one_classification() {
        let m = manifest(
            r"
apiVersion: seikika.com/v1alpha1
portal: {name: p, owner: group:a, seikika: '>=0.1'}
kinds:
  - {name: Waiver, role: meta, implements: [Mixed, PortalRecord], identityFrom: [c], sources: {default: [c]}, fields: {}}
  - {name: Finding, role: meta, implements: [PortalRecord], identityFrom: [c], sources: {default: [c]}, fields: {}}
  - {name: Service, implements: [Mixed], identityFrom: [c], sources: {default: [c]}, fields: {}}
scorecards:
  - {name: mixed, trait: Mixed, owner: group:a, levels: [ok], rules: []}
  - {name: enforced, trait: Mixed, role: meta, owner: group:a, levels: [ok], rules: []}
  - {name: records, trait: PortalRecord, owner: group:a, levels: [ok], rules: []}
  - {name: adopted, trait: PortalRecord, role: standard, owner: group:a, levels: [ok], rules: []}
",
        );
        let meta = meta_kinds(&m);
        let roles: Vec<_> = m
            .scorecards
            .iter()
            .map(|card| is_meta_scorecard(&m, card, &meta))
            .collect();
        assert_eq!(roles, [false, true, true, false]);
    }

    #[test]
    fn reserved_work_kinds_are_standards() {
        // The core's own declarations: Language and Unit describe the work, the rest are meta.
        let m: Manifest = serde_json::from_value(serde_json::json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "p", "owner": "group:a", "seikika": ">=0.1"},
            "kinds": seikika_model::reserved::declarations(),
        }))
        .unwrap();
        let meta = meta_kinds(&m);
        assert!(!is_meta_kind(&meta, "Language"));
        assert!(!is_meta_kind(&meta, "Unit"));
        for kind in m
            .kinds
            .iter()
            .filter(|k| k.reserved && !["Language", "Unit"].contains(&k.name.as_str()))
        {
            assert!(
                is_meta_kind(&meta, &kind.name),
                "{} is reserved and should stay meta",
                kind.name
            );
        }
    }
}
