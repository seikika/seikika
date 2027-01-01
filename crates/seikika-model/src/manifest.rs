//! Typed view of the manifest (`apiVersion: seikika.com/v1alpha1`). Only built after the document
//! has passed the JSON Schema, so shapes are guaranteed; these types add names to the data.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The complete portal configuration after includes have been merged, with kind extensions folded
/// into the kinds they extend (`crate::extend`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", remote = "Self")]
pub struct Manifest {
    pub api_version: String,
    pub portal: Portal,
    #[serde(default)]
    pub policies: Map<String, Value>,
    #[serde(default)]
    pub connectors: Vec<Connector>,
    /// Other products' APIs this portal answers, each served by its own program behind
    /// `/x/<name>/` (D01M96X8TGAM7WXTFXRARRX1PCQ, docs/design/surfaces.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<Surface>,
    /// Where notifications go besides the portal's inbox (docs/design/notifications.md §9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notifications: Option<Notifications>,
    /// How long results of scorecards are kept (docs/design/dashboards.md §5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<History>,
    /// How long the audit log is kept and who reads it (docs/design/audit-log.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audit: Option<Audit>,
    #[serde(default)]
    pub kinds: Vec<Kind>,
    /// Cross-kind field contracts declared by this portal or an included package.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traits: Vec<EntityTrait>,
    /// Other tools' data beside an entity, such as builds or incidents
    /// (docs/design/tool-panels.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<PanelRule>,
    #[serde(default)]
    pub scorecards: Vec<Scorecard>,
    /// Long-term focus programs that group scorecards and campaigns.
    #[serde(default)]
    pub tracks: Vec<Track>,
    /// Named groups of kinds, for readers: reports list the catalog group by group.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kind_groups: Vec<KindGroup>,
    /// Named catalog views with overlapping membership and shared display columns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<CatalogCollection>,
    /// Time-bound goals over existing scorecards (D01M7Y11G0YZT23W26Z9D3XW68Y).
    #[serde(default)]
    pub campaigns: Vec<Campaign>,
    /// Accepted failures. Each one cites a decision and names one rule on one entity.
    #[serde(default)]
    pub waivers: Vec<Waiver>,
    /// Rubrics coding agents assess entities with (assessments are data, read by scorecards).
    #[serde(default)]
    pub rubrics: Vec<Rubric>,
    /// Upstream tools the portal needs (`seikika doctor` checks them; D90).
    #[serde(default)]
    pub tools: BTreeMap<String, Tool>,
    pub authz: Option<Authz>,
    #[serde(default)]
    pub actions: Vec<Action>,
    /// Federated actions: child portals' actions offered here, and how a parent reaches this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub federation: Option<Federation>,
    /// The code hosts this portal reaches beyond plain git (`crate::forge`, docs/design/forges.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forges: Vec<Forge>,
    /// The CI systems this portal starts runs on, apart from the forges that host the code
    /// (`crate::ci`, docs/design/forges.md §4.7).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ci: Vec<CiHost>,
    /// How files resolve to languages and units, and what checks them
    /// (D01M9CRSW2S96VQCG91H9CDSGZN, docs/design/file-resolution.md). Its presence also feeds the
    /// reserved `Language` and `Unit` kinds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub languages: Option<crate::languages::Languages>,
    pub ui: Option<Ui>,
    pub mcp: Option<Value>,
    #[serde(default)]
    pub tests: Vec<String>,
    /// How this portal arranges federated pages: namespace order and focus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<PortalDisplay>,
    /// Fields other owners add to a kind under their namespace. Already folded into `kinds`; kept
    /// to describe who owns what. Not serialized, so a serialized manifest never folds twice.
    #[serde(default, skip_serializing)]
    pub kind_extensions: Vec<KindExtension>,
    /// Conflicts found while folding `kind_extensions`; `validate` reports them.
    #[serde(skip)]
    pub extension_conflicts: Vec<crate::extend::Conflict>,
    /// Where the folded parts of `kinds` are written ([`Manifest::written_at`]).
    #[serde(skip)]
    pub extension_places: Vec<(String, String)>,
    /// Locations from the loaded source, kept outside the canonical manifest.
    #[serde(skip)]
    pub field_origins: BTreeMap<(String, String), FieldOrigin>,
    /// Trusted package review roots, keyed by the kind and name of each included definition.
    /// Only the operator's source include can grant this permission.
    #[serde(skip)]
    pub review_sources: BTreeMap<(String, String), std::path::PathBuf>,
    /// Installed fragment declaring each opted-in definition, resolved by the loader.
    #[serde(skip)]
    pub review_files: BTreeMap<(String, String), std::path::PathBuf>,
}

/// The declaration behind a report field, in portal- or package-relative terms.
#[derive(Debug, Clone, Serialize)]
pub struct FieldOrigin {
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

impl Manifest {
    /// Note on each field and scorecard the groups that `authz.readers` names for it.
    fn name_readers(&mut self) {
        for grant in self.authz.iter().flat_map(|a| &a.readers) {
            for (kind, names) in &grant.fields {
                let Some(kind) = self.kinds.iter_mut().find(|k| &k.name == kind) else {
                    continue;
                };
                for name in names {
                    if let Some(field) = kind.fields.get_mut(name) {
                        field.readers.extend(grant.groups.iter().cloned());
                    }
                }
            }
            for (card, parts) in &grant.scorecards {
                let Some(card) = self.scorecards.iter_mut().find(|c| &c.name == card) else {
                    continue;
                };
                for part in parts {
                    let readers = card.readers.entry(part.clone()).or_default();
                    readers.extend(grant.groups.iter().cloned());
                }
            }
        }
    }

    /// A minimum level for new languages requires the reserved connector's inventory.
    pub fn requires_language_inventory(&self) -> bool {
        self.scorecards.iter().any(|card| {
            (card.kind == "Language"
                || self
                    .kinds
                    .iter()
                    .any(|kind| kind.name == "Language" && card.targets_kind(kind)))
                && card.ratchet.as_ref().is_some_and(|ratchet| {
                    ratchet["advisory"].as_bool() != Some(true)
                        && ratchet["newEntitiesAtLeast"].is_string()
                })
        })
    }

    /// The pointer to what the author wrote, for a pointer into a kind. An extension's fields,
    /// relations and map rules are folded into the kind it extends, which is often another team's
    /// file, so a mistake in one is reported under `kindExtensions`.
    pub fn written_at(&self, path: &str) -> Option<String> {
        self.extension_places.iter().find_map(|(folded, written)| {
            let rest = path.strip_prefix(folded.as_str())?;
            (rest.is_empty() || rest.starts_with('/')).then(|| format!("{written}{rest}"))
        })
    }

    /// Where kind `ki`'s map rule `ri` was written, for diagnostics, and whether it is an
    /// expansion of a wildcard rule after the first, whose expressions were already checked
    /// (D01M96RQE7Z3Y49AQTJZNDGBAZ7). A kind's own rule is at its authored index; a rule folded in
    /// from an extension keeps its index in the folded list, which [`Manifest::written_at`] turns
    /// into its place in the extension.
    /// An index out of range is its own place and no repeat.
    pub fn map_rule_at(&self, ki: usize, ri: usize) -> (usize, bool) {
        match self.kinds.get(ki).and_then(|k| k.map.get(ri)) {
            Some(MapRule {
                namespace: None,
                authored: Some(at),
                repeat,
                ..
            }) => (*at, *repeat),
            Some(r) => (ri, r.repeat),
            None => (ri, false),
        }
    }
}

impl<'de> Deserialize<'de> for Manifest {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut doc = Value::deserialize(d)?;
        // Before the fold, so an extension's sources are checked against its expanded rules.
        crate::entries::expand(&mut doc);
        let mut folded = crate::extend::fold(&mut doc);
        folded.conflicts.extend(crate::page::arrange(&mut doc));
        let mut m = Manifest::deserialize(doc).map_err(serde::de::Error::custom)?;
        m.extension_conflicts = folded.conflicts;
        m.extension_places = folded.written;
        m.name_readers();
        Ok(m)
    }
}

impl Serialize for Manifest {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Manifest::serialize(self, s)
    }
}

/// One `kindExtensions` entry: fields a team owns on a kind another team owns.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KindExtension {
    /// The kind extended.
    pub kind: String,
    /// The extension's namespace on the kind: its fields read as `entity.<namespace>.<field>`.
    pub namespace: String,
    /// Who owns the namespace.
    pub owner: Option<String>,
    /// What the extension is for.
    pub description: Option<String>,
    /// The extension's fields, without the namespace.
    #[serde(default)]
    pub fields: BTreeMap<String, Field>,
    /// Relations the extension adds to the kind. Their names may not shadow the kind's own.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub relations: BTreeMap<String, Relation>,
    /// How the namespace reads on an entity's page. It may name only the extension's own fields
    /// (entity-pages.md §8.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<ExtensionDisplay>,
}

/// A namespace's card on an entity page: its title and the facts it features.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExtensionDisplay {
    /// The card's title; the namespace when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The extension's fields to feature, by their names without the namespace.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<DisplayFact>,
}

/// The viewing portal's arrangement of pages: it orders and hides what other owners define, and
/// places sections on their kinds' pages. It never redefines their fields (entity-pages.md §8.2).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PortalDisplay {
    /// The namespace this portal is about: its card comes first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<String>,
    /// The order of namespace cards, and the namespaces left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespaces: Option<NamespaceOrder>,
    /// Sections this portal adds to or changes on a kind's page, by kind, whoever defines the kind.
    /// Already folded into `kinds`, and not serialized, so a serialized manifest never folds twice.
    #[serde(default, skip_serializing)]
    pub pages: BTreeMap<String, Value>,
}

/// `display.namespaces`: namespace cards in this order, then the rest; `hide` leaves some out.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NamespaceOrder {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hide: Vec<String>,
}

/// `federation:` (docs/design/federated-actions.md §5).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Federation {
    /// The kind whose entities are child portals (workspace `portal` records).
    pub portals: Option<String>,
    /// A parent's child portals by git repository, kept at their branch (`crate::federation`).
    #[serde(default)]
    pub children: Vec<GitChild>,
    /// `children` resolved by the loader: each child's key, the URL `clone_url` made of its `git`
    /// against the manifest's directory, and its branch. The server clones and runs exactly what
    /// the operator declared here, never a source a connector's record names. Set at load, not part
    /// of the canonical manifest.
    #[serde(skip)]
    pub resolved_children: Vec<ResolvedChild>,
    /// The manifest's directory, so the server names its own clone of a child per parent (two
    /// parents on one machine keep separate clones). Set at load, not part of the canonical manifest.
    #[serde(skip)]
    pub root: Option<String>,
    /// Local component portals, keyed by their report source segment.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub components: BTreeMap<String, ComponentPortal>,
    /// Parent-staged report artifacts, keyed by their namespace in the report.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub report_sources: BTreeMap<String, ReportSource>,
    /// Parent-approved equivalences between a child catalog record and a parent record.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub catalog_aliases: Vec<CatalogAlias>,
    /// Versioned standards shared with explicitly selected report sources.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub standards: BTreeMap<String, FederatedStandard>,
    /// What words mean across this portal and the portals below it: `shared` concepts merge,
    /// `distinct` homonyms stay apart (`crate::vocabulary`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub terms: BTreeMap<String, crate::vocabulary::TermDecl>,
    /// An undeclared collision is an error rather than a warning.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strict_terms: bool,
    /// The relation a caller needs on a child portal entity (default `can_run_actions`).
    pub permission: Option<String>,
    /// How a parent may dispatch this portal's actions: `{type: local}` or `{type: github-workflow, …}`.
    pub runner: Option<Value>,
    /// A parent's runners: `local.portals` (children a server may run in-process) and
    /// `github-workflow` (`repos`, `token`, `api`). The parent owns credentials, never the child.
    pub runners: Option<Value>,
    /// A parent's environment variable holding its approval signing key (64 hex characters).
    pub signing_key: Option<String>,
    /// Parent portals whose signed approvals this portal accepts on a dispatched run.
    #[serde(default)]
    pub accept_approvals_from: Vec<TrustedParent>,
    /// Identity schemes in external programs, by the provider name their identities start with.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub identity_providers: BTreeMap<String, IdentityProvider>,
}

/// A standard package's report contract and the operator's publication links for it.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FederatedStandard {
    pub title: String,
    pub version: String,
    #[serde(default)]
    pub role: StandardRole,
    #[serde(default)]
    pub kinds: Vec<String>,
    pub scorecards: Vec<String>,
    /// An audience-scoped federal report used by this adopter for comparisons.
    pub authority: Option<String>,
    /// Team publications whose copies of this standard are observations of this portal's policy.
    #[serde(default)]
    pub adopters: Vec<String>,
}

/// Whether the local portal issues or consumes the shared standard.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StandardRole {
    #[default]
    Issuer,
    Adopter,
}

/// A reviewed local portal and the working directory for its connectors.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ComponentPortal {
    /// Directory relative to the declaring component's working directory.
    pub directory: String,
    /// Manifest file or directory inside the component. Defaults to `.seikika`.
    pub portal: Option<String>,
}

/// A child's published report that the receiving portal reads, from one of four transports:
/// a staged file (`path`), a file at a git ref (`git` + `path`), a served portal (`url`), or a
/// command that prints it (`command`). See docs/design/federated-storage.md.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportSource {
    /// Artifact path relative to the parent manifest directory, or within the repository with
    /// `git`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Source label shown in the report.
    pub title: String,
    /// Permit inclusion in the guest report and offline publications (`audience: public`).
    #[serde(default)]
    pub public: bool,
    /// A served child portal's base URL; the parent reads its `/v1/views/report`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Environment variable holding the bearer token the parent reads a `url` source with. The
    /// child shapes what it publishes for that token's principal, so this is the child's ceiling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// A git repository (a path relative to the manifest directory, or a URL) holding `path`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git: Option<String>,
    /// The ref to read with `git` (default `HEAD`).
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub git_ref: Option<String>,
    /// A command whose standard output is the publication: a custom storage adapter.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command: Vec<String>,
    /// Environment variables passed to `command`; it starts with a cleared environment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub env: Vec<String>,
    /// Pin the artifact's bytes (`sha256:<hex>`); other bytes are refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    /// How old the source's data may be (`30s`, `15m`, `1h`, `1d`) before it shows as stale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_staleness: Option<String>,
    /// How often a server reads the source again (default `60s`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh: Option<String>,
    /// Who in this portal sees the source: `public`, `members`, `admins` (the default) or
    /// `group:<id>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience: Option<String>,
    /// Who must have published the source (docs/design/portal-identity.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<PublisherPin>,
}

/// Parse a duration written as a whole number and one unit: `s`, `m`, `h` or `d`.
pub fn parse_duration(s: &str) -> Option<std::time::Duration> {
    let (n, unit) = s.split_at(s.len().checked_sub(1)?);
    let n: u64 = n.parse().ok()?;
    let secs = match unit {
        "s" => n,
        "m" => n.checked_mul(60)?,
        "h" => n.checked_mul(3600)?,
        "d" => n.checked_mul(86_400)?,
        _ => return None,
    };
    Some(std::time::Duration::from_secs(secs))
}

/// An approved mapping from a child observation to an existing parent entity.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CatalogAlias {
    /// Source key path, from the parent to the child that owns `from`.
    pub source: Vec<String>,
    /// Kind shared by the child and parent catalog records.
    pub kind: String,
    /// Source-local child entity ID.
    pub from: String,
    /// Canonical parent entity ID.
    pub to: String,
}

/// One entry of `forges:`. Unset fields take the forge type's defaults (`crate::forge`).
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq, Eq)]
pub struct Forge {
    pub url: String,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub api: Option<String>,
    /// The environment variable holding the API token.
    pub token: Option<String>,
    /// Project paths (globs) a parent may dispatch CI to; default: the children it lists.
    pub projects: Option<Vec<String>>,
    /// A checkout of this portal takes who you are from your own token on this forge, not from
    /// `--as` (`seikika run --identity-token-file`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub identity: bool,
    /// Approvers' accounts on this forge, login → the forge's numeric account id. A login can
    /// pass to another account after a rename or deletion; the id cannot. When the map is not
    /// empty, an identity token must belong to the account listed for its login, and only a
    /// listed login may approve.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub users: std::collections::BTreeMap<String, u64>,
    /// The `ci:` host that runs `runner: {type: ci}` children on this forge, or `none`; default:
    /// the forge's own CI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ci: Option<String>,
}

/// One entry of `ci:`: a CI system, named so forges and executors can point at it.
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq, Eq)]
pub struct CiHost {
    pub name: String,
    /// `github-actions`, `gitlab-ci` or `http` (an executor-protocol service).
    #[serde(rename = "type")]
    pub kind: String,
    /// The web URL (`github-actions`, `gitlab-ci`; default the public host), or the service's
    /// endpoint (`http`, required).
    pub url: Option<String>,
    pub api: Option<String>,
    /// The environment variable holding the token.
    pub token: Option<String>,
    /// Where a forge project's CI runs here; `{project}` is the project's path. Default
    /// `{project}`.
    pub project: Option<String>,
    /// Projects (globs, after mapping) a parent may start runs in; default any.
    pub projects: Option<Vec<String>>,
}

/// One entry of `federation.children`, with the defaults `crate::federation` fills in.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct GitChild {
    pub git: String,
    pub branch: Option<String>,
    pub key: Option<String>,
}

/// A `federation.children` entry resolved by the loader: the operator-declared source the server
/// clones and runs, matched to a child by `key`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedChild {
    pub key: String,
    pub url: String,
    pub branch: String,
}

/// A parent whose approvals a child accepts, pinned by its signing key.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct TrustedParent {
    pub portal: String,
    /// `ed25519:<64 hex>`.
    pub key: String,
}

/// Identity and ownership metadata for a portal.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Portal {
    /// Portal-relative expected subject inventories keyed by resolved scorecard name.
    #[serde(
        default,
        rename = "expectedInventories",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub expected_inventories: BTreeMap<String, String>,
    pub name: String,
    pub title: Option<String>,
    pub owner: String,
    pub seikika: String,
    /// Optional identity artwork and accent for the hosted portal and generated reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branding: Option<crate::branding::Branding>,
    /// Optional portal-relative directories for rubrics whose assessments are shared with another portal.
    #[serde(
        default,
        rename = "assessmentDirectories",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub assessment_directories: BTreeMap<String, String>,
    /// Other portals, relative to this one, that the core describes alongside it, so their
    /// standards are scored here too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub describes: Vec<String>,
    /// Who publishes this portal: the provider that claims its identity where its report is built
    /// (docs/design/portal-identity.md). Reports carry the claim as `publication.publisher`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<PortalIdentity>,
}

/// `portal.identity`: the provider that claims this portal's identity, and its options.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PortalIdentity {
    /// `github`, `gitlab`, `declared`, or a provider in `federation.identityProviders`.
    pub provider: String,
    /// With `declared`: the identity, `declared:<authority>/<subject>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// With `github` or `gitlab`: the token audience (default `seikika`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience: Option<String>,
    /// With `github` or `gitlab`: the token issuer, when not the forge's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer: Option<String>,
    /// With `gitlab`: the variable holding the job's ID token (default `SEIKIKA_ID_TOKEN`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

/// `federation.identityProviders.<name>`: an identity scheme in an external program.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdentityProvider {
    pub command: Vec<String>,
    /// Environment variables passed to the command, which starts with a cleared environment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub env: Vec<String>,
}

/// `reportSources.<key>.publisher`: who must have published the source.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PublisherPin {
    /// The identity, `provider:authority/subject`.
    pub id: String,
    /// How the claim may have been established (its `via`), such as `github-oidc`; default: any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub via: Vec<String>,
    /// Attributes the publisher's claim must carry with these values, such as `ref`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attributes: BTreeMap<String, String>,
    /// `required`: refuse a publication without evidence the verifier checks. Default
    /// `optional`: verify evidence when there is some.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    /// The provider in `federation.identityProviders` that verifies evidence for this pin;
    /// default: the one named like the identity's scheme, if there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verifier: Option<String>,
}

impl PublisherPin {
    /// The name of the command provider that verifies evidence for this pin: its `verifier`,
    /// or else the identity's scheme.
    pub fn verifier_name(&self) -> &str {
        self.verifier
            .as_deref()
            .unwrap_or_else(|| self.id.split(':').next().unwrap_or_default())
    }
}

/// A configured connector and the records it supplies.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Connector {
    pub name: String,
    /// Declared by the core to feed reserved kinds; a portal can't set it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reserved: bool,
    pub package: String,
    /// A local executable path, resolved from the file that declared this connector.
    #[serde(skip)]
    pub resolved_package: Option<String>,
    pub runtime: String,
    pub config: Option<Value>,
    pub records: Vec<String>,
    #[serde(default)]
    pub refresh: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub freshness: BTreeMap<String, String>,
    /// Whether it may send people notifications (docs/design/notifications.md §8).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub notify: bool,
}

impl Connector {
    /// Local measurement jobs cannot be supplied by an independent dataset.
    pub fn is_local_measurement(&self) -> bool {
        self.package == "builtin:workspace"
            || (self.package == "builtin:runner"
                && self
                    .config
                    .as_ref()
                    .is_some_and(|cfg| cfg["inspect"] == true || cfg["localOnly"] == true))
    }
}

/// Another product's API, answered by a program `seikika serve` runs and puts behind
/// `/x/<name>/` (D01M96X8TGAM7WXTFXRARRX1PCQ). The program reads `/v1` as each caller.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Surface {
    /// The path segment the surface is served under: `/x/<name>/`.
    pub name: String,
    /// `builtin:<name>` (`seikika-surface-<name>`, shipped with Seikika), a released executable
    /// (`github:owner/repo[/app]@version`), or a path inside the image.
    pub package: String,
    /// The absolute path when `package` is a relative one, from the file that declares it.
    #[serde(skip)]
    pub resolved_package: Option<String>,
    /// Passed to the program as `SEIKIKA_SURFACE_CONFIG`, after `${env:…}` and `${secret:…}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<Value>,
    /// The largest request body passed to the program, in MiB; 1 when left out.
    #[serde(
        rename = "maxRequestMiB",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub max_request_mib: Option<u8>,
    /// Machine-client authentication handled by core before proxying this surface.
    #[serde(
        rename = "tokenExchange",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub token_exchange: Option<SurfaceTokenExchange>,
}

/// Credentials for a JWT exchange scoped to one surface mount.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceTokenExchange {
    /// Relative HTTP path within this surface, beginning with a slash.
    pub path: String,
    /// Public machine-client identifier.
    pub client_id: String,
    /// Secret reference for the machine client's password.
    pub client_secret: String,
    /// Secret reference for the signing key shared by replicas of this portal.
    pub signing_key: String,
    /// Seikika catalog user whose authorization the client inherits.
    pub user: String,
}

/// What a served portal remembers of its scorecards' results.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct History {
    /// Days kept; 0 records nothing. 400 when it is left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days: Option<u16>,
}

/// The audit log of a served portal: who did what, and what was refused.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Audit {
    /// Days kept in the database; 0 keeps nothing there. 400 when it is left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days: Option<u16>,
    /// Groups whose members read it, besides the portal's administrators.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub readers: Vec<String>,
}

/// Notifications sent outside the portal, besides its inbox.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Notifications {
    /// Email to the address the catalog has for each person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<NotificationEmail>,
    /// Requests to other systems, such as a chat channel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub webhooks: Vec<NotificationWebhook>,
}

/// How this portal sends email.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotificationEmail {
    /// The sender, as `portal@example.com` or `Portal <portal@example.com>`.
    pub from: String,
    /// `smtps://host[:port]`, or `smtp://host[:port]` with STARTTLS.
    pub server: String,
    /// The account on that server, if it needs one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    /// Secret reference for the account's password.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// The least severity that is emailed.
    #[serde(default = "Severity::high")]
    pub severity: Severity,
}

/// A receiver of the notifications in one catalog user's inbox.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotificationWebhook {
    /// Names the webhook to operators and in the delivery record.
    pub name: String,
    /// Secret reference for the address, since chat systems put their credential in it.
    pub url: String,
    /// The catalog user whose inbox it receives, so their permissions decide what it is sent.
    pub inbox: String,
    /// What the receiver reads.
    #[serde(default)]
    pub format: WebhookFormat,
    /// Secret reference for the key that signs `json` requests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
    /// The least severity that is sent.
    #[serde(default)]
    pub severity: Severity,
}

/// The body of a webhook request.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WebhookFormat {
    /// A signed event, as the Standard Webhooks specification describes.
    #[default]
    Json,
    /// `{"text": …}`, for a Slack incoming webhook and the systems that accept the same.
    Slack,
}

/// How much a notification matters to its reader, least first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Low,
    #[default]
    Normal,
    High,
    Critical,
}

impl Severity {
    fn high() -> Self {
        Self::High
    }

    /// The severity a notification names, `normal` when it names none.
    pub fn named(name: Option<&str>) -> Self {
        match name {
            Some("low") => Self::Low,
            Some("high") => Self::High,
            Some("critical") => Self::Critical,
            _ => Self::Normal,
        }
    }
}

/// Whether a kind holds the work or records about the portal's standards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KindRole {
    /// The work a portal rates, such as services, crates or pages (the default).
    Standard,
    /// Records about the portal's standards, such as waivers or findings.
    Meta,
}

/// An entity kind, its fields, relations, and source mappings.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kind {
    pub name: String,
    /// Declared by the core in every portal (D01M91JBXQ58ZQ5ECCKPE4DJB9W); a portal can't set it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reserved: bool,
    /// `meta` when the kind holds records about the portal's standards rather than the work, such
    /// as waivers or findings, so scorecards on it are meta-standards (D01M99MSSYG6AVHB0KMES4WRTK9).
    /// A reserved kind is meta unless the core declares it `standard`, as it does for `Language`
    /// and `Unit`, which describe the work (D01M9EKW8TNHM234TH7H35BRR3J).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<KindRole>,
    /// Who owns the kind's meaning: its base fields and identity. Others extend it by namespace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// `false` closes the kind to `kindExtensions`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensible: Option<bool>,
    /// The name readers see; reports fall back to the kind name split into words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// What the kind is, for people and agents.
    pub description: Option<String>,
    /// Named contracts implemented by this concrete kind.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub implements: Vec<String>,
    pub identity_from: Vec<String>,
    pub fields: BTreeMap<String, Field>,
    #[serde(default)]
    pub relations: BTreeMap<String, Relation>,
    pub sources: Sources,
    #[serde(default)]
    pub write_back: BTreeMap<String, String>,
    #[serde(default)]
    pub map: Vec<MapRule>,
    /// Pages, API definitions and images to read beside this kind's entities.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub documents: Vec<DocumentRule>,
    /// Which running workloads to show beside this kind's entities.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workloads: Option<WorkloadRule>,
    /// What readers see first: the facts on a card, the grid's default columns, an entity page's summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<KindDisplay>,
}

/// Finds an entity's running workloads by their labels. Workloads are shown to readers, never
/// fields: rules, scorecards and publications do not read them.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WorkloadRule {
    /// `<connector>/<record kind>`, or `*/<record kind>` for every connector entry.
    pub from: String,
    /// CEL over `entity`: a map with `selector`, and optionally `namespace` and `cluster`; or
    /// null for an entity that runs nowhere.
    pub select: String,
    /// Who may see them, as a field's facet: anyone who can view the entity unless this says less.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facet: Option<String>,
    /// Who of those may also read the logs, as a facet; `none`, like leaving it out, is nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logs: Option<String>,
}

impl WorkloadRule {
    /// The facet of the logs, or `None` when the portal shows no logs.
    pub fn logs_facet(&self) -> Option<&str> {
        self.logs.as_deref().filter(|f| *f != "none")
    }

    /// Whether the rule reads this connector entry's records of this kind.
    pub fn reads(&self, connector: &str, record_kind: &str) -> bool {
        reads_source(&self.from, connector, record_kind)
    }
}

/// Shows what another tool knows about an entity, such as its builds. Panels are shown to readers,
/// never fields: rules, scorecards and publications do not read them.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PanelRule {
    /// Its name in the API, unique in the portal.
    pub name: String,
    /// Its heading on the page.
    pub title: String,
    /// The kinds of entity it can appear on.
    pub kinds: Vec<String>,
    /// `<connector>/<record kind>`, or `*/<record kind>` for every connector entry.
    pub from: String,
    /// CEL over `entity`: the key of the entity in the tool, a list of keys, or null for none.
    pub select: String,
    /// CEL over `record`: the key or keys a stored record belongs to. Without it the panel is
    /// live: the connector is asked about the entity's key when someone looks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// CEL over `record` and `key`: what one line of the panel says, or null to leave it out.
    pub show: String,
    /// CEL over `key`: where the tool shows the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// What an empty panel says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empty: Option<String>,
    /// Who may see it, as a field's facet: anyone who can view the entity unless this says less.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facet: Option<String>,
    /// Whether the page of an entity that owns some of these shows the lines of all it owns.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub team: bool,
}

impl PanelRule {
    /// Whether the rule reads this connector entry's records of this kind.
    pub fn reads(&self, connector: &str, record_kind: &str) -> bool {
        reads_source(&self.from, connector, record_kind)
    }

    /// The record kind in `from`.
    pub fn record_kind(&self) -> &str {
        self.from.split_once('/').map_or("", |(_, kind)| kind)
    }
}

/// Whether `from`, as `<connector>/<record kind>` or `*/<record kind>`, names this source.
fn reads_source(from: &str, connector: &str, record_kind: &str) -> bool {
    from.split_once('/')
        .is_some_and(|(c, k)| k == record_kind && (c == "*" || c == connector))
}

/// A nominal contract over fields shared by multiple concrete entity kinds.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EntityTrait {
    /// Stable name used by implementers and scorecards.
    pub name: String,
    /// Meaning of this capability, rendered in schema introspection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Values an implementing kind can supply. Observations may still be absent.
    pub fields: BTreeMap<String, TraitField>,
}

/// The read contract of one trait field, independent of how a concrete kind obtains it.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TraitField {
    /// Manifest field type, e.g. string, enum or ref.
    #[serde(rename = "type")]
    pub ty: String,
    /// Meaning of this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Semantic unit of measurement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Permitted enum values, compared without regard for order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<String>>,
    /// Item type for a list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<String>,
    /// Target kind for a reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

/// How a kind's entities are shown. Each named field must be a field of the kind.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KindDisplay {
    /// A text field shown under the entity's name; reports fall back to `description`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// The facts that matter most, in order: on cards, as grid columns, and atop the entity's page.
    #[serde(default)]
    pub facts: Vec<DisplayFact>,
    /// The field a kind's grid groups by when a reader first opens it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_by: Option<String>,
    /// The field cards and the grid sort by when a reader first opens them; a leading `-` sorts
    /// largest first, such as `-share` for languages. Unset, they sort by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort_by: Option<String>,
    /// The page template the kind's entities use (`guide` when unset).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// What the kind is, in the words its owner chooses, with a link to read more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<DisplayAbout>,
    /// The words readers see for each relation (`^name` for the inbound side), or `false` to hide it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub relations: BTreeMap<String, RelationLabel>,
    /// Entities reached over several relations that readers see as related, such as whoever uses an
    /// API that this one provides.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub through: Vec<DisplayThrough>,
    /// The question each page section answers, by section id, in the kind's own words.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub questions: BTreeMap<String, String>,
    /// Page sections the kind's entities leave out, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hide: Vec<String>,
    /// A page spec patching the template (tier 2): sections by id, new sections and their blocks,
    /// with display expressions (entity-pages.md §4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<serde_json::Value>,
}

impl KindDisplay {
    /// Whether any key changes the page from the default template.
    pub fn shapes_page(&self) -> bool {
        self.template.is_some()
            || self.about.is_some()
            || !self.relations.is_empty()
            || !self.questions.is_empty()
            || !self.hide.is_empty()
            || self.page.is_some()
    }
}

/// Entities a page lists though no single relation links them to it.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayThrough {
    /// The relations to follow in order; `^name` follows one backwards.
    pub path: Vec<String>,
    /// The words readers see for them.
    pub label: String,
    /// Whether they relate to this entity (`in`) or it relates to them (`out`).
    #[serde(default)]
    pub direction: ThroughDirection,
}

/// Which way a `through` relation points.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ThroughDirection {
    In,
    #[default]
    Out,
}

/// A kind's own description for its entity pages, and where to read more.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayAbout {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
}

/// How a relation reads on a page: the words readers see, or `false` to leave it out.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum RelationLabel {
    Label(String),
    Shown(bool),
}

/// One featured fact: a field name, or a field with the words and unit readers see.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum DisplayFact {
    Field(String),
    Labelled {
        field: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
        /// Which way the value improves, `lower` or `higher`, as comparative rules say it. Left
        /// out, readers infer it from scorecard checks that compare the field with a number.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        better: Option<String>,
    },
}

impl DisplayFact {
    /// The field this fact shows.
    pub fn field(&self) -> &str {
        match self {
            DisplayFact::Field(f) | DisplayFact::Labelled { field: f, .. } => f,
        }
    }
}

/// The type and derivation or authority of an entity field.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Field {
    #[serde(rename = "type")]
    pub ty: String,
    /// Semantic unit used to check that values are comparable between trait implementers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    pub values: Option<Vec<String>>,
    pub to: Option<String>,
    pub items: Option<String>,
    pub facet: Option<String>,
    /// Groups that may read it although its facet does not admit them, from `authz.readers`.
    #[serde(skip)]
    pub readers: Vec<String>,
    pub computed: Option<String>,
    /// Fixed relation sequence for this computation. Prefix inbound steps with a caret.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traverse: Vec<String>,
    pub authority: Option<Authority>,
    /// What the field means, for people and agents.
    pub description: Option<String>,
    /// The extension namespace that added this field (`ci` for `ci.pipeline`), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    /// The owner of the extension that added this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Why the field is going and what replaces it (`reserved.deprecated`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecated: Option<String>,
}

/// Configuration for resolving an authoritative field value. CODEOWNERS teams (`@acme/payments`)
/// match the reserved `Group` whose `externalIds` hold `github:acme/payments` or
/// `gitlab:acme/payments`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Authority {
    #[serde(rename = "type")]
    pub ty: String,
    pub claim: String,
    pub rules: String,
    pub path: String,
}

/// The concrete kinds a named catalog relation can point to. Serialize a legacy scalar as a scalar.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum RelationTarget {
    Kind(String),
    Kinds(Vec<String>),
}

impl RelationTarget {
    /// Allowed kinds in declaration order.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        let names = match self {
            Self::Kind(kind) => std::slice::from_ref(kind),
            Self::Kinds(kinds) => kinds.as_slice(),
        };
        names.iter().map(String::as_str)
    }

    /// Whether an entity with this concrete kind is a valid target.
    pub fn contains(&self, kind: &str) -> bool {
        self.iter().any(|name| name == kind)
    }

    /// A human-readable list for diagnostics and operator output.
    pub fn label(&self) -> String {
        self.iter().collect::<Vec<_>>().join(" or ")
    }
}

/// A relation to its allowed target kinds and its unresolved-edge policy.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Relation {
    pub to: RelationTarget,
    #[serde(default)]
    pub many: bool,
    /// Explicit bounds on the distinct counterparts observed at either endpoint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cardinality: Option<RelationCardinality>,
    /// `report` (default) or `ignore`: whether dropped edges (no such target) are a diagnostic.
    pub unresolved: Option<String>,
}

impl Relation {
    /// Whether consumers present multiple outgoing targets. Explicit outgoing bounds take precedence.
    pub fn is_many(&self) -> bool {
        self.cardinality
            .as_ref()
            .and_then(|bounds| bounds.outgoing)
            .map_or(self.many, |bound| !bound.at_most_one())
    }
}

/// Per-declaration outgoing and incoming bounds. An omitted endpoint accepts any count.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RelationCardinality {
    /// Checked once per entity of the relation's declaring kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outgoing: Option<RelationBound>,
    /// Checked once per entity of any of the allowed target kinds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incoming: Option<RelationBound>,
}

/// The number of distinct, resolved counterparts required at one endpoint.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
pub enum RelationBound {
    #[serde(rename = "0..1")]
    AtMostOne,
    #[serde(rename = "1..1")]
    ExactlyOne,
    #[serde(rename = "1..*")]
    AtLeastOne,
}

impl RelationBound {
    /// Whether the absence of an observed counterpart needs a diagnostic.
    pub fn required(self) -> bool {
        matches!(self, Self::ExactlyOne | Self::AtLeastOne)
    }

    /// Whether two distinct resolved counterparts conflict.
    pub fn at_most_one(self) -> bool {
        matches!(self, Self::AtMostOne | Self::ExactlyOne)
    }
}

/// Source precedence for merging fields of an entity.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Sources {
    pub default: Vec<String>,
    #[serde(default)]
    pub fields: BTreeMap<String, Vec<String>>,
}

/// Expressions mapping connector records into entity fragments and relations.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MapRule {
    pub from: String,
    pub source: Option<String>,
    /// The extension namespace whose fields this rule sets: derive prefixes each key it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    pub id: String,
    pub set: String,
    #[serde(default)]
    pub relations: BTreeMap<String, String>,
    /// The rule's index in the `map` it was written in, kept when a wildcard rule beside it
    /// expanded (`crate::entries::AT`).
    #[serde(default, rename = "$at", skip_serializing)]
    pub authored: Option<usize>,
    /// An expansion of a wildcard rule after the first (`crate::entries::REPEAT`).
    #[serde(default, rename = "$repeat", skip_serializing)]
    pub repeat: bool,
}

impl MapRule {
    /// `(connector, record kind)` from `from: <connector>/<record kind>`.
    pub fn from_parts(&self) -> (&str, &str) {
        self.from
            .split_once('/')
            .unwrap_or((self.from.as_str(), ""))
    }
    /// The source label fragments from this rule carry (default `connector:<connector>`).
    pub fn source_label(&self) -> String {
        self.source
            .clone()
            .unwrap_or_else(|| format!("connector:{}", self.from_parts().0))
    }
}

/// Attaches a document to an entity from each record of one kind. Documents are inputs readers
/// see, never fields: rules, scorecards and publications do not read them.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DocumentRule {
    /// `<connector>/<record kind>`, or `*/<record kind>` for every connector entry.
    pub from: String,
    /// CEL: the id of the entity the document belongs to.
    pub id: String,
    /// CEL: a map with `path`, `format` and `content`, and optionally `title`, `section`,
    /// `position` and `source`; or null when this record carries no document.
    pub document: String,
    /// Who may read it, as a field's facet: anyone who can view the entity unless this says less.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facet: Option<String>,
}

impl DocumentRule {
    /// `(connector, record kind)`; the connector is `*` for every entry.
    pub fn from_parts(&self) -> (&str, &str) {
        self.from
            .split_once('/')
            .unwrap_or((self.from.as_str(), ""))
    }
}

/// A set of rules and levels used to evaluate entities of a kind.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scorecard {
    pub name: String,
    /// A heading for people and agents (reports show it next to the name).
    pub title: Option<String>,
    /// What the standard is and why: shown by reports and `describe`.
    pub description: Option<String>,
    /// One concrete kind. Empty only when the manifest selects a trait.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// A declared cross-kind contract, mutually exclusive with kind.
    #[serde(default, rename = "trait", skip_serializing_if = "Option::is_none")]
    pub target_trait: Option<String>,
    /// `meta` when the scorecard rates the portal's standards though its kind holds the work, such
    /// as whether every Language has a profile, or `standard` for the reverse. When unset, the
    /// targeted kinds' roles decide (D01M9G81BV4VF2JAF993WB1PPG1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<KindRole>,
    pub owner: String,
    /// Optional track this scorecard belongs to (`tracks[].name`).
    pub track: Option<String>,
    pub levels: Vec<String>,
    pub applies_to: Option<String>,
    /// Portal-relative expected subjects file for report coverage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_inventory: Option<String>,
    /// Raw score outcomes to inspect at named lifecycle moments.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lifecycle: BTreeMap<String, String>,
    /// Why the standard matters: the outcome it protects, for readers deciding whether to care.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    /// Further reading: the decision, design doc or outside source behind it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    /// Prose to publish alongside the resolved scorecard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guidance: Option<StandardGuidance>,
    /// A comparative scorecard: the subject against its peers, rule by rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compare: Option<Compare>,
    pub rules: Vec<Rule>,
    /// `{newEntitiesAtLeast: <level>}`: ratchet policy for entities new since the baseline.
    pub ratchet: Option<Value>,
    pub facets: Option<Value>,
    /// Groups that may read the `summary` or the `details` although its facet does not admit
    /// them, from `authz.readers`.
    #[serde(skip)]
    pub readers: BTreeMap<String, Vec<String>>,
}

impl Scorecard {
    /// Whether an expression depends on independent report execution coverage.
    pub fn reads_execution_gaps(&self) -> bool {
        let reads = |expr: &str| {
            expr.contains("executionGaps")
                && seikika_expr::analysis::analyse(expr)
                    .is_ok_and(|a| a.identifiers.contains("executionGaps"))
        };
        self.applies_to.as_deref().is_some_and(reads)
            || self.rules.iter().any(|r| {
                reads(&r.check)
                    || r.evidence.as_deref().is_some_and(reads)
                    || r.measure.as_deref().is_some_and(reads)
                    || r.value.as_deref().is_some_and(reads)
            })
    }

    /// Who may see a scorecard's summary or details.
    pub fn facet(&self, part: &str) -> &str {
        self.facets
            .as_ref()
            .and_then(|facets| facets.get(part))
            .and_then(Value::as_str)
            .unwrap_or(if part == "summary" { "public" } else { "owner" })
    }

    /// Whether this concrete kind is eligible before evaluating the per-entity appliesTo.
    pub fn targets_kind(&self, kind: &Kind) -> bool {
        match &self.target_trait {
            Some(name) => kind.implements.contains(name),
            None => self.kind == kind.name,
        }
    }

    /// Authored target name, for human-facing labels. See target_trait for the discriminator.
    pub fn target_label(&self) -> &str {
        self.target_trait.as_deref().unwrap_or(&self.kind)
    }
}

/// Prose that can be rendered for people and agents alongside a scorecard.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StandardGuidance {
    pub id: String,
    pub description: String,
    pub procedure: String,
    /// How a consumer looks up the subject of this standard before editing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preflight: Option<GuidancePreflight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rubric: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<GuidanceSource>,
}

/// Subject input expected by a standard's published preflight command.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GuidancePreflight {
    Path,
    Entity,
}

/// The owning package and file recorded when an include resolves its guidance.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GuidanceSource {
    pub package: String,
    pub version: String,
    pub file: String,
}

/// Who a comparative scorecard compares: one subject, scored beside each peer.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Compare {
    pub subject: String,
    pub peers: Vec<String>,
    /// How rule standings add up to the overall standing per peer (D01M87WF2QZVPTD8CGDZKY133CD).
    #[serde(default, skip_serializing_if = "VerdictRule::is_default")]
    pub verdict: VerdictRule,
}

/// A comparison's verdict rule: behind if any rule is behind, or the majority of its rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum VerdictRule {
    #[default]
    AnyBehind,
    Majority,
}

impl VerdictRule {
    /// Whether this is the default rule, which the manifest may leave unsaid.
    pub fn is_default(&self) -> bool {
        *self == Self::AnyBehind
    }

    /// The rule's name as the manifest spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AnyBehind => "anyBehind",
            Self::Majority => "majority",
        }
    }
}

/// A long-term focus program (Soundcheck "track").
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Track {
    pub name: String,
    pub title: Option<String>,
    pub owner: String,
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
}

/// A titled URL: where to read more about a standard, rule or track.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Link {
    pub title: String,
    pub url: String,
}

/// Kinds that readers think of together (the docs, the code, the CI), listed as one group.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct KindGroup {
    pub name: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub kinds: Vec<String>,
}

/// A named view of concrete assets. Name and kind are available on every row.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CatalogCollection {
    pub name: String,
    pub title: Option<String>,
    pub description: Option<String>,
    #[serde(rename = "trait", default, skip_serializing_if = "Option::is_none")]
    pub target_trait: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<String>,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cards: BTreeMap<String, CollectionCards>,
    #[serde(rename = "where")]
    pub predicate: Option<CollectionPredicate>,
}

impl CatalogCollection {
    /// Resolve an explicit roster in declaration order, or expand the selected trait's implementers.
    pub fn member_kinds<'a>(&'a self, manifest: &'a Manifest) -> Vec<&'a str> {
        if let Some(name) = &self.target_trait {
            manifest
                .kinds
                .iter()
                .filter(|kind| kind.implements.contains(name))
                .map(|kind| kind.name.as_str())
                .collect()
        } else {
            self.kinds.iter().map(String::as_str).collect()
        }
    }
}

/// Choose card facts by a string field on an imported broad kind.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CollectionCards {
    pub discriminator: String,
    pub variants: BTreeMap<String, Vec<String>>,
}

/// Exact scalar matching on a common field. Missing observations never match.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CollectionPredicate {
    pub field: String,
    pub equals: Value,
}

/// One scorecard goal inside a campaign.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignInclude {
    pub scorecard: String,
    pub at_least: Option<String>,
    #[serde(default)]
    pub rules: Vec<String>,
}

/// A checkpoint on the way to a campaign's `targetPercent`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignMilestone {
    pub name: String,
    pub target_percent: u8,
}

/// The days on which a campaign reminds the owners of entities that do not meet it.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignReminders {
    /// On the campaign's `start`.
    #[serde(default)]
    pub start: bool,
    /// Days before its `end`; 0 is the last day.
    #[serde(default)]
    pub days_before: Vec<u16>,
}

/// A time-bound goal over existing scorecards (Soundcheck "campaign" / Cortex "initiative").
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Campaign {
    pub name: String,
    pub title: Option<String>,
    pub track: Option<String>,
    pub owner: String,
    pub description: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub target_percent: Option<u8>,
    #[serde(default)]
    pub draft: bool,
    /// Optional lifecycle override (`draft` | `scheduled` | `active` | `ended`).
    pub status: Option<String>,
    #[serde(default)]
    pub milestones: Vec<CampaignMilestone>,
    /// When owners of what still falls short are told; nobody is when it is left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reminders: Option<CampaignReminders>,
    pub includes: Vec<CampaignInclude>,
}

impl Campaign {
    /// Fleet goal percent (default 100).
    pub fn target_percent(&self) -> u8 {
        self.target_percent.unwrap_or(100)
    }
}

/// An upstream tool: the version required and how mise installs it.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    pub version: String,
    /// The mise tool id (kept; `install.mise` is the same).
    pub mise: Option<String>,
    pub version_args: Option<Vec<String>>,
    /// The tool's id for each installer `seikika tools install` can run: `mise`, `aqua`, `pypi`.
    pub install: Option<serde_json::Map<String, Value>>,
}

/// A rubric: the questions an agent answers when it assesses an entity of `kind`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Rubric {
    pub name: String,
    pub kind: String,
    pub description: Option<String>,
    /// The entity field that versions what is assessed (default `hash`): an assessment whose
    /// `subjectHash` differs from it is stale.
    pub subject: Option<String>,
    /// An optional boolean entity field selecting subjects for this rubric.
    #[serde(
        rename = "scopeField",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub scope_field: Option<String>,
    /// Require a rubric version even on older assessment files.
    #[serde(
        rename = "requireRubricHash",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub require_rubric_hash: bool,
    /// Every verdict must quote the text it rests on (D01M92BWVDKYNJ0Z8V319RV4E96).
    #[serde(
        rename = "requireQuotes",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub require_quotes: bool,
    /// Held-out cases that qualify an assessor for this rubric (D01M92BWVM0DGQ2WAM3F7CZGK53).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibration: Option<Calibration>,
    /// Lifecycle moments at which an agent must inspect these judgments.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lifecycle: BTreeMap<String, String>,
    pub criteria: Vec<Criterion>,
    /// Documentation and examples that explain how to apply the rubric.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
}

/// Where a rubric's calibration cases live and the bars an assessor must meet on them.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Calibration {
    /// Directory of calibration cases, relative to the portal.
    pub cases: String,
    /// Lowest chance-corrected agreement (Gwet's AC1) with the expected verdicts.
    #[serde(
        rename = "minAgreement",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub min_agreement: Option<f64>,
    /// Lowest share of expected fails the assessor also fails.
    #[serde(
        rename = "minFailRecall",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub min_fail_recall: Option<f64>,
    /// Lowest agreement of an assessor with itself across repeated runs.
    #[serde(
        rename = "minStability",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub min_stability: Option<f64>,
    /// Lowest share of expected fails and unsures that a check-answering (L1) assessor escalates.
    #[serde(
        rename = "minEscalationRecall",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub min_escalation_recall: Option<f64>,
    /// Highest share of expected passes that a check-answering (L1) assessor escalates.
    #[serde(
        rename = "maxPassEscalation",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub max_pass_escalation: Option<f64>,
    /// Highest share of check answers that are `cant-tell`.
    #[serde(
        rename = "maxAbstain",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub max_abstain: Option<f64>,
}

impl Calibration {
    /// The check-answering (L1) bars, with their defaults: escalation recall, pass escalation and
    /// abstention.
    pub fn check_bars(&self) -> (f64, f64, f64) {
        (
            self.min_escalation_recall.unwrap_or(0.95),
            self.max_pass_escalation.unwrap_or(0.4),
            self.max_abstain.unwrap_or(0.3),
        )
    }

    /// The agreement, fail-recall and stability bars, with their defaults.
    pub fn bars(&self) -> (f64, f64, f64) {
        (
            self.min_agreement.unwrap_or(0.6),
            self.min_fail_recall.unwrap_or(0.7),
            self.min_stability.unwrap_or(0.85),
        )
    }
}

impl Rubric {
    /// The field assessments are versioned by (`subject`, default `hash`).
    pub fn subject(&self) -> &str {
        self.subject.as_deref().unwrap_or("hash")
    }
}

/// One question of a rubric, with optional guidance on how to answer it.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Criterion {
    pub name: String,
    pub question: String,
    pub guidance: Option<String>,
    /// Fields that together version all evidence needed for this question.
    #[serde(
        rename = "evidenceFields",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub evidence_fields: Vec<String>,
    /// The criterion's meaning, counted: rewording keeps verdicts, a new revision makes them due.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u32>,
    /// Earlier names of this criterion, newest first; verdicts under them answer this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaces: Vec<String>,
    /// Representative cases with the verdict each should get. A passing and a failing example
    /// show assessors where the criterion draws its line; they are calibration fixtures, not
    /// assessments, so they don't change the rubric's hash.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<CriterionExample>,
    /// Yes/no observations a cheap assessor answers from the brief (`normal`, `abnormal` or
    /// `cant-tell`) to decide whether the criterion needs a full verdict. They triage; they never
    /// pass the criterion, so they don't change the rubric's hash
    /// (docs/design/inspection-programs.md §3.5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<CriterionCheck>,
}

/// One yes/no observation that triages a criterion.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CriterionCheck {
    /// Unique within the criterion.
    pub id: String,
    /// The question, answerable from the brief alone.
    pub ask: String,
}

/// One representative case for a criterion and the verdict it should get.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CriterionExample {
    /// `pass` or `fail`.
    pub verdict: String,
    /// The situation, described so an assessor can recognise it in a real subject.
    pub case: String,
    /// Why that situation gets this verdict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// A scorecard check and its optional evidence, measure, and guidance.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Rule {
    pub name: String,
    /// A short human name; reports spell out `name` when it is missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub level: String,
    pub check: String,
    /// CEL evaluated when the rule fails: what makes it fail (usually a list of items).
    pub evidence: Option<String>,
    /// CEL evaluated when the rule fails: a number the ratchet compares instead of the evidence
    /// count (lines in a file, occurrences of a pattern). Larger is worse.
    pub measure: Option<String>,
    /// When enabled, the ratchet compares stable evidence keys and their occurrence counts.
    #[serde(
        default,
        rename = "findingIdentity",
        skip_serializing_if = "Option::is_none"
    )]
    pub finding_identity: Option<bool>,
    /// CEL evaluated for every in-scope entity: the number a comparison compares.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// `lower` or `higher`: which way `value` improves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub better: Option<String>,
    /// The unit of `value`, for reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Relative difference within which two values are at parity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tolerance: Option<f64>,
    pub fix: Option<String>,
    /// Why the rule matters, beyond what it checks and how to fix it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    /// Further reading behind the rule.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    /// Connector whose records this rule reads. When that connector is skipped, a missing
    /// value is an expected `unknown` and the ratchet does not refuse `--ci` for it.
    #[serde(default, rename = "dataFrom")]
    pub data_from: Option<String>,
}

/// An accepted failure. The rule stays visible as `waived` and counts as a pass for the level.
/// Removing the waiver makes a still-failing rule a regression. Closing the gap, so the rule
/// passes without the waiver, is a new decision, not an edit of the one this cites.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Waiver {
    pub entity: String,
    pub scorecard: String,
    pub rule: String,
    /// A decision file id (`docs/decisions/<id>.md`).
    pub decision: String,
    pub reason: String,
    /// `waiver` (the default) or `mitigated`: other rules on the entity meet the rule's intent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Last day the waiver holds (UTC `YYYY-MM-DD`). Required by validation; after it the rule
    /// fails again (D01M8Z2FXGPT86NTKBEAVKGYMW1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
    /// Files the waiver depends on: it lapses as soon as one no longer has the pinned digest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub until: Vec<WaiverPin>,
    /// For a mitigated waiver, the `scorecard/rule`s on the same entity that meet its intent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mitigations: Vec<String>,
    /// Why the waiver no longer holds (expired, or a pinned file changed), when the loader found
    /// it lapsed. A lapsed waiver waives nothing. Not part of the manifest.
    #[serde(skip)]
    pub lapsed: Option<String>,
}

/// A file a waiver depends on, pinned by content.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WaiverPin {
    /// Path from the portal root.
    pub file: String,
    /// Lowercase hex SHA-256 of the file's bytes when the waiver was decided.
    pub sha256: String,
}

/// Authorization model, tests, and tuple derivations for the portal.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Authz {
    pub model: String,
    #[serde(default)]
    pub tests: Vec<String>,
    pub tuples: Vec<TupleDerivation>,
    /// Groups that may read parts of the catalog their facets keep from them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub readers: Vec<ReaderGrant>,
}

/// Lets the members of some groups read named restricted fields and scorecard parts, of the
/// entities they may view, and nothing else.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ReaderGrant {
    pub groups: Vec<String>,
    /// Field names by kind.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, Vec<String>>,
    /// `summary` or `details`, by scorecard.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scorecards: BTreeMap<String, Vec<String>>,
}

/// Static tuples or an expression that emits tuples for each entity of a kind.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum TupleDerivation {
    Static {
        #[serde(rename = "static")]
        tuples: Vec<Value>,
    },
    Kind {
        kind: String,
        emit: String,
    },
}

fn day2() -> String {
    "day2".into()
}

fn can_run_actions() -> String {
    "can_run_actions".into()
}

/// An operation that can be run against an entity.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Action {
    pub name: String,
    pub kind: String,
    #[serde(default = "day2")]
    pub scope: String,
    pub description: String,
    pub inputs: Value,
    #[serde(default = "can_run_actions")]
    pub permission: String,
    pub approval: Option<String>,
    #[serde(default)]
    pub context: BTreeMap<String, ContextLookup>,
    #[serde(default)]
    pub preconditions: Vec<String>,
    pub executor: Value,
    pub expect: Option<Expect>,
    pub unverified: Option<bool>,
    pub annotations: Option<Value>,
    pub mcp: Option<Value>,
    pub ui: Option<ActionUi>,
}

/// A query for entities made available to an action as context.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ContextLookup {
    pub kind: String,
    #[serde(rename = "where")]
    pub where_: String,
}

/// The postcondition and refreshes used to verify an action.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Expect {
    pub postcondition: String,
    #[serde(default)]
    pub refresh: Vec<Refresh>,
    pub within: String,
}

/// A connector refresh requested while verifying an action.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Refresh {
    pub connector: String,
    pub kind: String,
    pub selector: Option<String>,
    pub ids: Option<String>,
}

/// The UI bundle associated with an action.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ActionUi {
    pub bundle: String,
}

/// UI bundles of a portal: its own components and pages (docs/design/ui-bundles.md).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Ui {
    #[serde(default)]
    pub bundles: Vec<UiBundle>,
}

/// A directory of built JavaScript that the portal serves. Its entry module exports components.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UiBundle {
    pub name: String,
    /// A directory, from the file that declares the bundle when it is relative.
    pub path: String,
    /// The absolute `path`, from the file that declares it.
    #[serde(skip)]
    pub resolved_path: Option<String>,
    /// The directory of the package that declares it, which its files must stay in.
    #[serde(skip)]
    pub package_root: Option<std::path::PathBuf>,
    /// Whether the package that declares it was downloaded and has no current pin.
    #[serde(skip)]
    pub unpinned: bool,
    /// The module to load, from `path`. Only its directory is served.
    pub entry: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub framework: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mounts: Vec<UiMount>,
}

impl UiBundle {
    /// Where the entry module is on disk.
    pub fn entry_file(&self) -> std::path::PathBuf {
        std::path::Path::new(self.resolved_path.as_deref().unwrap_or(&self.path)).join(&self.entry)
    }

    /// Why the portal does not serve a package's files, if it does not.
    pub fn left_out(&self) -> Option<&'static str> {
        if self.leaves_its_package() {
            Some("the package names hidden files or files outside its own directory")
        } else if self.unpinned {
            Some("seikika.lock has no current pin for the package. Run `seikika install`")
        } else {
            None
        }
    }

    /// Whether a package names files that are not its own, also through a link, or hidden ones.
    fn leaves_its_package(&self) -> bool {
        let Some(root) = &self.package_root else {
            return false;
        };
        let module = self.entry_file();
        match (root.canonicalize(), module.canonicalize()) {
            (Ok(root), Ok(module)) => match module.strip_prefix(root) {
                // A bundle has no use for hidden files.
                Ok(own) => own
                    .iter()
                    .any(|part| part.as_encoded_bytes().starts_with(b".")),
                Err(_) => true,
            },
            // A missing file is another problem, with its own message.
            _ => false,
        }
    }

    /// Whether `entry` is a script below `path`. The portal publishes the directory it stands in, so
    /// it serves no other: a step up or a hidden directory would publish what nobody meant to.
    pub fn entry_is_servable(&self) -> bool {
        let plain = |part: &str| {
            !part.starts_with('.')
                && !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_@.-".contains(c))
        };
        self.entry.split('/').all(plain)
            && [".js", ".mjs"].iter().any(|end| self.entry.ends_with(end))
    }
}

impl Ui {
    /// The pages that the portal shows, by name, and the place and the reason of each `page:` mount
    /// that it leaves out: one without a title or a component, or whose name is taken.
    pub fn pages(&self) -> (Vec<UiPage<'_>>, Vec<(String, String)>) {
        let (mut pages, mut left_out) = (Vec::<UiPage>::new(), Vec::new());
        for (i, bundle) in self.bundles.iter().enumerate() {
            for (j, mount) in bundle.mounts.iter().enumerate() {
                let Some(name) = mount.slot.strip_prefix("page:") else {
                    continue;
                };
                let reason = match (&mount.title, &mount.component) {
                    (Some(title), Some(component)) if pages.iter().all(|p| p.name != name) => {
                        pages.push(UiPage {
                            bundle: &bundle.name,
                            name,
                            title,
                            component,
                            with: mount.with.as_ref(),
                        });
                        continue;
                    }
                    (Some(_), Some(_)) => format!("another mount already adds the page {name}"),
                    (None, _) => format!("the page {name} has no title for the menu"),
                    (_, None) => format!("the page {name} names no component to draw it"),
                };
                left_out.push((format!("/ui/bundles/{i}/mounts/{j}"), reason));
            }
        }
        (pages, left_out)
    }
}

/// A page that a bundle adds to the portal's menu.
#[derive(Debug)]
pub struct UiPage<'a> {
    pub bundle: &'a str,
    pub name: &'a str,
    pub title: &'a str,
    pub component: &'a str,
    pub with: Option<&'a Map<String, Value>>,
}

/// A place in the portal that a bundle fills.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UiMount {
    /// `page:<name>` is a page of its own, at `#page/<name>`.
    pub slot: String,
    /// The page's name in the menu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The id of the component that draws the page, such as `acme/costs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
    /// Settings that the component gets as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Map<String, Value>>,
}

impl Manifest {
    /// All possible kind names after one forward or reverse (`^relation`) step.
    pub fn relation_step(&self, reachable: &BTreeSet<&str>, step: &str) -> BTreeSet<&str> {
        let mut next = BTreeSet::new();
        for k in &self.kinds {
            if let Some(name) = step.strip_prefix('^') {
                if k.relations
                    .get(name)
                    .is_some_and(|r| r.to.iter().any(|t| reachable.contains(t)))
                {
                    next.insert(k.name.as_str());
                }
            } else if reachable.contains(k.name.as_str())
                && let Some(r) = k.relations.get(step)
            {
                next.extend(r.to.iter());
            }
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logs_are_nobodys_until_a_facet_is_named() {
        let rule = |logs: Option<&str>| WorkloadRule {
            from: "*/kubernetes-workload".into(),
            select: "null".into(),
            facet: None,
            logs: logs.map(Into::into),
        };
        assert_eq!(rule(None).logs_facet(), None);
        assert_eq!(rule(Some("none")).logs_facet(), None);
        assert_eq!(rule(Some("owner")).logs_facet(), Some("owner"));
        assert!(rule(None).reads("east", "kubernetes-workload"));
    }

    #[test]
    fn a_panel_reads_the_record_kind_it_names() {
        let mut rule: PanelRule = serde_json::from_value(serde_json::json!({
            "name": "builds", "title": "Builds", "kinds": ["Component"], "from": "ci/build",
            "select": "null", "show": "null"}))
        .unwrap();
        assert_eq!(rule.record_kind(), "build");
        assert!(rule.reads("ci", "build") && !rule.reads("other", "build"));
        rule.from = "*/build".into();
        assert!(rule.reads("other", "build") && !rule.reads("other", "release"));
    }

    #[test]
    fn severities_are_ordered_and_an_unnamed_one_is_normal() {
        let names = ["low", "normal", "high", "critical"].map(|n| Severity::named(Some(n)));
        assert!(names.is_sorted_by(|a, b| a < b));
        assert_eq!(Severity::named(None), Severity::Normal);
        assert_eq!(Severity::named(Some("other")), Severity::Normal);
        let email: NotificationEmail = serde_json::from_value(serde_json::json!({
            "from": "portal@acme.example", "server": "smtps://mail.acme.example"}))
        .unwrap();
        assert_eq!(email.severity, Severity::High);
    }
}
