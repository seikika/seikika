//! The scenario file: one organization, its teams, the standards packages they own, the portals
//! they run, the facts those portals read, and what must hold.
//!
//! A scenario is small on purpose. Packages and portals hold ordinary manifest fragments, so what
//! the harness checks is the real manifest model. The harness fills in what every scenario would
//! repeat: `apiVersion`, the `portal` block, and owners, which default to the owning team.

use seikika_model::vocabulary::TermDecl;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Team types the gallery and diagrams know.
pub const TEAM_TYPES: &[&str] = &[
    "leadership",
    "stream-aligned",
    "platform",
    "enabling",
    "complicated-subsystem",
    "division",
    "function",
    "community",
    "acquired",
];

/// Interaction modes: Team Topologies' three, plus the lines other structures draw.
pub const INTERACTION_MODES: &[&str] = &[
    "collaboration",
    "x-as-a-service",
    "facilitating",
    "dotted-line",
    "member",
    "reports-to",
];

/// One organization: its teams, packages, portals, records and assertions.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scenario {
    /// Slug, also the file name.
    pub name: String,
    /// Human title for the catalog.
    pub title: String,
    /// The structure family, e.g. `Team Topologies`, `Matrix`, `Acquisition`.
    pub pattern: String,
    /// One sentence: what this organization is.
    pub summary: String,
    /// Markdown: why organizations look like this, and what Seikika does for them.
    #[serde(default)]
    pub story: String,
    /// What a reader should notice, one line each.
    #[serde(default)]
    pub highlights: Vec<String>,
    /// Federation capabilities this scenario exercises (for the catalog's filters).
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// One sentence for the gallery: how a leader recognizes their own organization in this one.
    #[serde(default)]
    pub recognize: String,
    /// How the organization groups its people, for the gallery's finder: `platform`, `product`,
    /// `function`, `matrix`, `community`, `hierarchy`, `self-managed`, `assurance`, `portfolio`,
    /// `acquisition`, `region`, `open-source`, `code-structure` or `rollout`.
    #[serde(default)]
    pub grouping: Vec<String>,
    /// The structure's full-stack squad, and how many of it to run (`crate::squads`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub squads: Option<crate::squads::Squads>,
    /// Where the structure comes from.
    #[serde(default)]
    pub references: Vec<Reference>,
    /// The organization chart.
    pub teams: Vec<Team>,
    /// Standards packages by key; a key like `ci@2` lets two versions coexist.
    #[serde(default)]
    pub packages: BTreeMap<String, Package>,
    /// Facts every portal can read, by `<connector>/<record kind>`. A portal reads the records of
    /// the connectors it declares.
    #[serde(default)]
    pub world: BTreeMap<String, Vec<Value>>,
    /// Portals by key; the key is also the component directory in an export.
    pub portals: BTreeMap<String, PortalSpec>,
    /// What must hold, checked on every run.
    #[serde(default, rename = "assert")]
    pub assertions: Vec<Assertion>,
}

/// A source the structure comes from.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    /// Title of the source.
    pub title: String,
    /// Where to read it, when it is online.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// A team or group in the organization chart.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Team {
    /// Stable id; owners are `group:<id>`.
    pub id: String,
    /// Display name.
    pub title: String,
    /// `leadership`, `stream-aligned`, `platform`, `enabling`, `complicated-subsystem`,
    /// `community` (a guild or chapter), `division`, `function` or `acquired`.
    #[serde(rename = "type")]
    pub kind: String,
    /// The team it reports to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Lines outside the hierarchy: a dotted line in a matrix, a guild membership, a service.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interactions: Vec<Interaction>,
}

/// A line between two teams outside the reporting hierarchy.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Interaction {
    /// The other team's id.
    pub with: String,
    /// `collaboration`, `x-as-a-service`, `facilitating` (Team Topologies), `dotted-line`,
    /// `member` (guild or chapter) or `reports-to`.
    pub mode: String,
}

/// A standards package one team owns.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Package {
    /// The package's name when two keys are versions of one package (`ci@1`, `ci@2` → `ci`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Team id.
    pub owner: String,
    /// Semantic version.
    pub version: String,
    /// What the package checks.
    #[serde(default)]
    pub description: String,
    /// A manifest fragment: connectors, kinds, kindExtensions, scorecards.
    pub manifest: Value,
}

/// One portal: who runs it, what it includes, and where it sits in the federation.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PortalSpec {
    /// Team id of the portal's operators.
    pub owner: String,
    /// Display name; defaults to the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The portal that composes this one's results; none for a root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Package keys, merged in order with the `include` rules.
    #[serde(default)]
    pub include: Vec<String>,
    /// The portal's own manifest fragment.
    #[serde(default)]
    pub manifest: Value,
    /// Which world records a connector reads here, as CEL over `record` by connector name: the
    /// scenario's stand-in for connector config such as a GitLab group. Records the expression
    /// rejects (or can't evaluate) are left out.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scope: BTreeMap<String, String>,
    /// Records only this portal reads, by `<connector>/<record kind>`.
    #[serde(default)]
    pub fixtures: BTreeMap<String, Vec<Value>>,
    /// `federation.terms` for the portals below this one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub terms: BTreeMap<String, TermDecl>,
    /// `federation.strictTerms`: an undeclared collision is an error.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strict_terms: bool,
    /// `federation.catalogAliases`: a child's record that is one of this portal's entities.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<Alias>,
}

/// A child record that is one of the parent's entities (`federation.catalogAliases`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Alias {
    /// Source path below this portal, e.g. `startup` or `startup/web`.
    pub source: String,
    /// The kind shared by the child record and the parent entity.
    pub kind: String,
    /// The child's entity id.
    pub from: String,
    /// The parent's entity id.
    pub to: String,
}

/// A claim about the result, as CEL.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Assertion {
    /// What the assertion claims, in words.
    pub name: String,
    /// CEL over `portals`, `views`, `teams` and `org`; passes when it is `true`.
    pub expect: String,
}

impl Scenario {
    /// Parse a scenario from YAML (or JSON).
    pub fn parse(text: &str) -> Result<Scenario, String> {
        serde_norway::from_str(text).map_err(|e| e.to_string())
    }

    /// The owner reference for a team id: `group:<id>`.
    pub fn group(team: &str) -> String {
        format!("group:{team}")
    }
}
