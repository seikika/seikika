//! The evidence a package ships for its own definitions (D01M99N8QYMHMHDV1N7H97AV9EZ).
//!
//! A package proves its scorecards, rules, kinds and fields in its own test portal,
//! `<package>/tests/seikika.yaml`, which includes the package and pins outcomes over fixtures. A
//! portal that includes the package can't repeat those tests: they read the package's fixtures. So
//! when a portal is described, each included package's test portal is loaded once and its coverage
//! credits the including portal's definitions, but only a definition whose content is the one the
//! test portal tested. A parameter that changes a rule changes its hash, and the credit lapses.

use crate::model::hash;
use crate::portal::Local;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What a package's test portal shows for one rule.
#[derive(Debug, Default, Clone)]
pub(crate) struct RuleEvidence {
    hash: String,
    /// The [`card_scope`] of the scorecard the rule was tested on.
    scope: String,
    /// Outcomes a passing assertion pins for the rule.
    pub(crate) witnesses: crate::meta::Witnesses,
    pub(crate) outcomes: BTreeSet<String>,
    /// `[pass, fail, unknown]` over the test portal's fixtures.
    pub(crate) fixture: [u64; 3],
}

/// What a package's test portal shows for one scorecard.
#[derive(Debug, Default, Clone)]
pub(crate) struct CardEvidence {
    /// The [`card_scope`] it was tested with.
    scope: String,
    levels: Vec<String>,
    rules: BTreeMap<String, String>,
    pub(crate) tested: bool,
    pub(crate) fixture_levels: BTreeMap<String, u64>,
}

/// What a package's test portal shows for one kind.
#[derive(Debug, Default, Clone)]
pub(crate) struct KindEvidence {
    hash: String,
    pub(crate) tested: bool,
    pub(crate) fixture_entities: usize,
}

/// What a package's test portal shows for one field: fixture entities, and those with a value.
#[derive(Debug, Default, Clone)]
pub(crate) struct FieldEvidence {
    hash: String,
    pub(crate) fixture: (u64, u64),
}

/// The evidence of every package a portal includes, by definition.
#[derive(Debug, Default)]
pub(crate) struct Evidence {
    connectors: BTreeMap<String, usize>,
    rules: BTreeMap<(String, String), RuleEvidence>,
    cards: BTreeMap<String, CardEvidence>,
    kinds: BTreeMap<String, KindEvidence>,
    fields: BTreeMap<(String, String), FieldEvidence>,
}

/// Fixtures exercise the declared record interface. They never establish that
/// a particular deployment, token or command works.
fn interface(c: &seikika_model::manifest::Connector) -> String {
    hash(&(&c.name, &c.package, &c.runtime, &c.records))
}

impl Evidence {
    pub(crate) fn connector(&self, c: &seikika_model::manifest::Connector) -> usize {
        self.connectors
            .get(&interface(c))
            .copied()
            .unwrap_or_default()
    }

    /// A rule's evidence, when the test portal tested this very rule on a card of the same scope.
    pub(crate) fn rule(
        &self,
        m: &seikika_model::Manifest,
        sc: &seikika_model::manifest::Scorecard,
        r: &seikika_model::manifest::Rule,
    ) -> Option<&RuleEvidence> {
        self.rules
            .get(&(sc.name.clone(), r.name.clone()))
            .filter(|e| e.hash == hash(r) && e.scope == card_scope(m, sc))
    }

    /// A scorecard's evidence, when the test portal tested the same scope, levels and rules. Its
    /// owner and track may differ: they don't change what the card rates or how. A different
    /// `appliesTo`, such as another `reviewScope`, rates other entities, so the credit lapses.
    pub(crate) fn card(
        &self,
        m: &seikika_model::Manifest,
        sc: &seikika_model::manifest::Scorecard,
    ) -> Option<&CardEvidence> {
        let rules: BTreeMap<String, String> =
            sc.rules.iter().map(|r| (r.name.clone(), hash(r))).collect();
        self.cards
            .get(&sc.name)
            .filter(|e| e.scope == card_scope(m, sc) && e.levels == sc.levels && e.rules == rules)
    }

    /// A kind's evidence, when the test portal declares the same kind.
    pub(crate) fn kind(&self, k: &seikika_model::manifest::Kind) -> Option<&KindEvidence> {
        self.kinds.get(&k.name).filter(|e| e.hash == hash(k))
    }

    /// A field's evidence, when the test portal declares the same field on the same kind.
    pub(crate) fn field(
        &self,
        kind: &str,
        name: &str,
        f: &seikika_model::manifest::Field,
    ) -> Option<&FieldEvidence> {
        self.fields
            .get(&(kind.to_owned(), name.to_owned()))
            .filter(|e| e.hash == hash(f))
    }
}

/// What a scorecard rates: its kind and which of that kind's entities. Evidence holds only for
/// the scope it was tested on.
pub(crate) fn card_scope(
    m: &seikika_model::Manifest,
    sc: &seikika_model::manifest::Scorecard,
) -> String {
    if let Some(name) = &sc.target_trait {
        let implementers: BTreeSet<_> = m
            .kinds
            .iter()
            .filter(|k| sc.targets_kind(k))
            .map(|k| &k.name)
            .collect();
        let contract = m.traits.iter().find(|t| t.name == *name);
        return hash(&(name, contract, implementers, &sc.applies_to));
    }
    hash(&(&sc.kind, &sc.applies_to))
}

/// The test portal a package ships, if it has one.
pub(crate) fn test_portal(package: &Path) -> Option<std::path::PathBuf> {
    let dir = package.join("tests");
    ["seikika.yaml", "seikika.yml", "seikika.json"]
        .iter()
        .any(|f| dir.join(f).is_file())
        .then_some(dir)
}

/// Load each package's test portal and collect what it proves. A package without a test portal,
/// or whose test portal fails to load, adds nothing: its definitions stay untested here.
pub(crate) fn gather(local: &Local) -> Evidence {
    let mut out = Evidence::default();
    let own = local.root.canonicalize().ok();
    for package in &local.packages {
        let Some(dir) = test_portal(package) else {
            continue;
        };
        // A package's own test portal is already described with its own tests.
        if let (Ok(dir), Some(own)) = (dir.canonicalize(), &own)
            && dir == *own
        {
            continue;
        }
        match load(&dir) {
            Ok(evidence) => out.merge(evidence),
            Err(e) => eprintln!(
                "seikika describe: the test portal of package {} adds no evidence: {e}",
                package.display()
            ),
        }
    }
    out
}

fn load(dir: &Path) -> Result<Evidence, String> {
    let test = crate::portal::load(dir)?;
    let m = &test.manifest;
    let crate::meta::FixtureEvidence {
        coverage,
        boundaries,
        rules: fixture,
        levels,
    } = crate::meta::fixture_evidence(&test)?;
    let (pinned, cards) = crate::meta::test_mentions(coverage.scores);
    let pop = crate::model::population(&test);
    let mut out = Evidence::default();
    for c in m.connectors.iter().filter(|c| !c.reserved) {
        if let Some(counts) = test.fixture_records.get(&c.name)
            && c.records.iter().all(|k| counts.contains_key(k))
        {
            out.connectors
                .insert(interface(c), c.records.iter().map(|k| counts[k]).sum());
        }
    }
    for sc in &m.scorecards {
        out.cards.insert(
            sc.name.clone(),
            CardEvidence {
                scope: card_scope(m, sc),
                levels: sc.levels.clone(),
                rules: sc.rules.iter().map(|r| (r.name.clone(), hash(r))).collect(),
                tested: cards.contains(&sc.name),
                fixture_levels: levels.get(&sc.name).cloned().unwrap_or_default(),
            },
        );
        for r in &sc.rules {
            let key = (sc.name.clone(), r.name.clone());
            out.rules.insert(
                key.clone(),
                RuleEvidence {
                    hash: hash(r),
                    scope: card_scope(m, sc),
                    witnesses: boundaries.get(&key).cloned().unwrap_or_default(),
                    outcomes: pinned.get(&key).cloned().unwrap_or_default(),
                    fixture: fixture.get(&key).copied().unwrap_or_default(),
                },
            );
        }
    }
    for k in &m.kinds {
        let ids = pop.get(&k.name).map(|p| p.0.as_slice()).unwrap_or_default();
        out.kinds.insert(
            k.name.clone(),
            KindEvidence {
                hash: hash(k),
                tested: ids.iter().any(|id| coverage.entities.contains(id)),
                fixture_entities: ids.len(),
            },
        );
        for (name, f) in &k.fields {
            let with = pop
                .get(&k.name)
                .map_or(0, |p| p.1.get(name).copied().unwrap_or(0));
            out.fields.insert(
                (k.name.clone(), name.clone()),
                FieldEvidence {
                    hash: hash(f),
                    fixture: (ids.len() as u64, with),
                },
            );
        }
    }
    Ok(out)
}

impl Evidence {
    /// Two packages rarely define the same thing; when they do, the first package included counts.
    fn merge(&mut self, other: Evidence) {
        self.connectors.extend(other.connectors);
        for (k, v) in other.rules {
            self.rules.entry(k).or_insert(v);
        }
        for (k, v) in other.cards {
            self.cards.entry(k).or_insert(v);
        }
        for (k, v) in other.kinds {
            self.kinds.entry(k).or_insert(v);
        }
        for (k, v) in other.fields {
            self.fields.entry(k).or_insert(v);
        }
    }
}

/// Per outcome, the larger of two fixture counts: the same fixtures seen twice are not twice the
/// evidence.
pub(crate) fn stronger(a: [u64; 3], b: [u64; 3]) -> [u64; 3] {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])]
}

/// Per level, the larger of two counts of fixture entities.
pub(crate) fn stronger_levels(
    mut a: BTreeMap<String, u64>,
    b: &BTreeMap<String, u64>,
) -> BTreeMap<String, u64> {
    for (level, n) in b {
        let slot = a.entry(level.clone()).or_default();
        *slot = (*slot).max(*n);
    }
    a
}
