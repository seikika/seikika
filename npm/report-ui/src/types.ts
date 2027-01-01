// The report document `seikika report` inlines into the page (report_json in
// crates/seikika-cli/src/report.rs). Fields the Rust side writes as null are optional here.

export type Level = string;
export type Outcome = "pass" | "fail" | "unknown" | string;
export type Standing = "ahead" | "parity" | "behind" | "unknown";

export interface Link {
  title?: string | null;
  url: string;
}

export interface Rubric {
  name: string;
  kind: string;
  description?: string | null;
  subject?: string | null;
  criteria: { name: string; question: string; guidance?: string | null }[];
  links?: Link[];
  /** Canonical revision of this published definition, comparable to an assessment's recorded hash. */
  rubricHash?: string;
}

export interface RuleDef {
  level: Level;
  fix?: string | null;
  check: string;
  basis: "judged" | "measured";
  title?: string;
  rationale?: string;
  links?: Link[];
  value?: string | null;
  better?: "lower" | "higher" | string | null;
  unit?: string | null;
}

export interface ScorecardDef {
  title?: string | null;
  description?: string | null;
  rationale?: string | null;
  links?: Link[];
  /** Concrete target for a kind-scoped standard. */
  kind?: string;
  /** Named contract and its resolved concrete kinds for a trait-scoped standard. */
  trait?: string;
  targetKinds?: string[];
  levels: Level[];
  owner?: string | null;
  track?: string | null;
  rules: Record<string, RuleDef>;
  compare?: unknown;
  appliesTo?: string;
  /** The adopted or issued standard as recorded by the portal that published these rules. */
  standard?: Pick<SharedStandard, "title" | "version">;
  /** `meta` when it rates part of the portal's own model, from the core. Older reports leave it out. */
  role?: "standard" | "meta" | null;
}

export interface Score {
  level: Level;
  rules: Record<string, Outcome>;
  values?: Record<string, unknown>;
  measures?: Record<string, number | null>;
  evidence?: Record<string, string | string[]>;
}

/** The next step on one scorecard, decided in the core (crates/seikika-api/src/view/next.rs). */
export interface ViewNext {
  state: "unrun" | "top" | "blocked" | "none";
  level?: Level;
  rules?: string[];
}

/** The compact view facts a report embeds per entity (`$defs/facts` of entity-view.schema.json). */
export interface EntityViewFacts {
  owner?: { owner?: string; status?: string | null; source: "ownership" | "owner" | "kind" | "portal" | "steward"; team?: string | null };
  /** In a compact child publication: the position of this entity's owner in `ownerSets`. */
  ownerIndex?: number;
  location?: { url: string; repository?: string; path?: string | null; from: string };
  next?: Record<string, ViewNext>;
  /** The page's display expressions evaluated for this entity, keyed `section/index`. */
  blocks?: Record<string, BlockValue>;
  /** Federated views (v2): what the word means here, and the term's steward. */
  term?: ViewTerm;
  /** Federated views (v2): each visible portal that reports the entity, the primary first. */
  sources?: ViewSource[];
  /** Federated views (v2): one card per extension namespace, in the viewing portal's order. */
  namespaces?: ViewNamespace[];
  /** Federated views (v2): federation findings about visible sources only. */
  findings?: ViewFinding[];
  /** Federated views (v2): an aliased source's own fields, under its own kind. */
  foreign?: { portal: string; kind: string; fields: Record<string, unknown> }[];
  /** Federated views (v2): per field, what each source reported where more than one did. */
  reported?: Record<string, { values: Record<string, unknown>; conflict: boolean }>;
  /** Federated views (v2): per scorecard, each source's level and whether they agree. */
  results?: Record<string, { agreement: boolean; sources: { portal: string; level: string }[] }>;
}

export interface ViewTerm {
  name: string;
  meaning: "shared" | "inherited" | "distinct" | "unique" | "collision";
  qualifier?: string | null;
  steward?: string | null;
  uses?: { portal: string; kind: string }[];
}

export interface ViewSource {
  portal: string;
  title?: string | null;
  team?: string | null;
  owner?: string | null;
  kind: string;
  primary?: boolean;
  packages?: { name: string; version?: string | null }[];
}

export interface ViewNamespace {
  namespace: string;
  label: string;
  owner?: string | null;
  package?: string | null;
  definedBy?: string;
  versions?: Record<string, string>;
  facts: { field: string; label: string; unit?: string | null; value: unknown; from: string }[];
}

export interface ViewFinding {
  code: string;
  severity: "info" | "warning" | "error";
  message: string;
  sources?: string[];
}

/** One evaluated block: its parameters with every expression filled in, hidden by `when`, or the error. */
export type BlockValue = { params: Record<string, unknown> } | { hidden: true } | { error: string };

export interface Comparison {
  subject: string;
  peers: string[];
  verdict: Record<string, Standing>;
  verdictRule: "anyBehind" | "majority";
  rules: Record<string, Record<string, Standing>>;
  titles?: Record<string, string | null>;
  facts?: Record<string, Record<string, unknown>>;
  reads?: Record<string, string[]>;
  fields?: Record<string, string | null>;
  scores?: Record<string, Score>;
  [extra: string]: unknown;
}

export interface CampaignInclude {
  scorecard: string;
  atLeast?: Level | null;
  rules?: string[] | null;
}

export interface Campaign {
  title?: string | null;
  track?: string | null;
  owner?: string | null;
  description?: string | null;
  start?: string | null;
  end?: string | null;
  targetPercent?: number | null;
  draft?: boolean;
  includes: CampaignInclude[];
  status?: string | null;
  inScope?: number | null;
  meeting?: number | null;
  percent?: number | null;
  onTarget?: boolean | null;
  measure?: number | null;
  sinceStart?: SinceStart | null;
  milestones?: Milestone[] | null;
  entities?: Record<string, { meeting: boolean; gaps?: string[] }> | null;
}

export interface Milestone {
  name: string;
  targetPercent: number;
  met: boolean;
}

export interface Paydown {
  from: number;
  now: number;
  percentDone: number;
}

export interface SinceStart {
  start?: string | null;
  recorded?: string | null;
  entitiesShort?: Paydown;
  measure?: Paydown;
}

export interface Track {
  title?: string | null;
  owner?: string | null;
  description?: string | null;
  links?: Link[];
}

/** A named projection. Member IDs refer to concrete entities in the same snapshot. */
export interface CatalogCollection {
  name: string;
  title: string;
  description?: string | null;
  kinds: string[];
  columns: string[];
  members: string[];
  /** Resolved per-entity facts for card discriminator overrides. */
  cardFacts?: Record<string, string[]>;
}

type RelationBound = "0..1" | "1..1" | "1..*";

export interface Kind {
  title?: string | null;
  description?: string | null;
  /** Each field's type and meaning. Reports from before fields were published leave it out. */
  fields?: Record<string, KindField>;
  /** Outgoing relation definitions. `many` describes targets per source; older reports omit this map. */
  relations?: Record<string, {
    to: string | string[];
    many: boolean;
    cardinality?: { outgoing?: RelationBound; incoming?: RelationBound };
  }>;
  /** What readers see first, from the manifest. */
  display?: KindDisplayHints | null;
  /** The part of the portal's own model the kind holds (`scorecard`, `campaign`, …); absent for the work's kinds. */
  model?: string | null;
  /**
   * `meta` when the kind holds records about the standards, such as waivers, without being part of the
   * model; `standard` on a reserved kind that describes the work, such as Language.
   */
  role?: "meta" | "standard" | null;
  /** Declared by the core in every portal: listed in the meta-catalog even before it holds anything. */
  reserved?: boolean;
  /** For a reserved kind, the shape of its ids and where its entities come from, in the core's words. */
  docs?: { id: string; source: string } | null;
  /** The kind's page when its display keys change the template; else readers use `pageTemplates`. */
  page?: import("./entity-page/types").PageSpec | null;
  /** The fields its scorecards read, featured when its display names no facts (tier 0). */
  inferredFacts?: string[];
  /** Each kind extension's display, by namespace: the label and facts its owner chose. */
  namespaces?: Record<string, { label?: string | null; facts?: KindDisplayHints["facts"] }>;
}

/** One field of a kind as the manifest declares it. */
export interface KindField {
  type: string;
  unit?: string;
  items?: string | null;
  values?: string[] | null;
  description?: string | null;
  owner?: string | null;
  /** Declared, unrestricted fields referenced by the calculation. A conditional may read fewer. */
  computedInputs?: string[];
  definitionSource?: { file: string; package?: string; version?: string };
}

/** A kind's display hints: the summary field, the featured facts in order, and the grid's grouping. */
export interface KindDisplayHints {
  summary?: string | null;
  facts?: (string | { field: string; label?: string | null; unit?: string | null; better?: "lower" | "higher" | null })[];
  groupBy?: string | null;
  /** The field cards and the grid first sort by; a leading `-` sorts largest first. */
  sortBy?: string | null;
  /** The page template (`guide` when unset). */
  template?: string | null;
  /** What the kind is, in its owner's words, with a link to read more. */
  about?: { text?: string | null; link?: string | null } | null;
  /** Words for each relation (`^name` inbound); `false` leaves it off the page. */
  relations?: Record<string, string | false>;
  /** Entities reached over several relations (`^name` follows one backwards) that the page lists as related. */
  through?: { path: string[]; label: string; direction?: "in" | "out" }[];
  /** The question each section answers, by section id. */
  questions?: Record<string, string>;
  /** Sections left off the page, by id. */
  hide?: string[];
}

export interface KindGroup {
  name: string;
  title?: string | null;
  description?: string | null;
  kinds: string[];
}

export interface LifecyclePlan {
  at: string;
  snapshot: string;
  indexTree: string | null;
  blocked: boolean;
  obligations: {entity: string; rubric: string; criterion: string; state: string; reason: string; enforcement: string; recordedVerdict: string | null; blocked: boolean}[];
  missingScopes: {rubric: string; reason: string; blocked: boolean}[];
  checks: {entity: string | null; scorecard: string; rule: string | null; outcome: string; held?: boolean; blocked: boolean}[];
}

export interface ReaderStudy {
  name: string;
  audience: string;
  evidence: string;
  attempts: number;
  successes: number;
  dimensions: { label: string; before: number; after: number }[];
  verdicts: { name: string; status: string }[];
  cautions: string;
  backlog?: { id: string; title: string }[];
  trials?: Record<string, number>;
}

export interface ReportData {
  readerEvidence?: ReaderStudy;
  editionNote?: string;
  /** Optional editorial context supplied by the publisher. Never scoring input. */
  readingPath?: {
    title: string;
    attribution: string;
    steps: { id: string; title: string; note: string; url?: string }[];
  };
  lifecycle?: LifecyclePlan;
  portal: string;
  portalName?: string;
  /** Identity for the viewing portal, even when a descendant supplies the data. */
  branding?: import("./lib/branding").Branding;
  rebellionSummary?: {
    format: string;
    observedAssignments: number;
    activeRejections: number;
    unknownAssignments: number;
    missingSources: number;
    legacySources: number;
    staleSources: number;
    standards: {issuer: string; standard: string; revision: string; observedAssignments: number; activeRejections: number; unknownAssignments: number}[];
  };
  organization?: string;
  viewer?: string;
  viewerMethod?: "guest";
  publicCatalog?: boolean;
  /** The operator's own modules and pages, as the server that sent this report serves them. A saved report has none. */
  ui?: { bundles: { name: string; module: string }[]; pages: { name: string; title: string; component: string; with: Record<string, unknown> }[] };
  federationStatus?: { code: string; detail: string; pending: boolean };
  actions?: ReportAction[];
  children?: ReportChild[];
  /** Deep publications use one-based node indices. Parent zero denotes this report. */
  sourceTree?: (ReportChild & { parent: number })[];
  catalogAliases?: CatalogAlias[];
  entities?: Record<string, ReportEntity>;
  /** Shared field origins for compact child publications, scoped to this source. */
  provenanceSets?: Record<string, string>[];
  /** Shared owners for compact child publications, found by a view's `ownerIndex`. */
  ownerSets?: NonNullable<EntityViewFacts["owner"]>[];
  /** In a compact child publication: entities leave out `relations.in`, which repeats `out`. */
  incomingFromOutgoing?: boolean;
  assessmentKinds?: string[];
  /** Assessment entities after combining reports, where the same kind can have different mappings. */
  assessmentIds?: string[];
  rubrics?: Record<string, Rubric>;
  publication?: { asOf?: string };
  sources?: Record<string, { receipt?: Receipt; title: string; parent?: string; name?: string; portal?: string; local?: boolean; repository?: boolean; commit?: string; digest?: string; snapshot?: string | number | null; error?: string; standardRole?: "issuer" | "adopter" }>;
  sharedStandards?: Record<string, SharedStandard>;
  standardLinks?: Record<string, { authority?: string | null; adopters: string[] }>;
  standardStatuses?: StandardStatus[];
  entitySources?: Record<string, EntitySource>;
  entityObservations?: Record<string, (EntitySource & { detail?: ReportEntity; overview?: Record<string, unknown> })[]>;
  entityRedirects?: Record<string, string>;
  comparisonSources?: Record<string, string>;
  snapshot?: string | number | null;
  catalog: Record<string, string[]>;
  entityOverview?: Record<string, Record<string, unknown>>;
  kinds?: Record<string, Kind>;
  kindGroups?: KindGroup[];
  /** Named catalog projections calculated for the viewer of this snapshot. */
  collections?: CatalogCollection[];
  tracks?: Record<string, Track>;
  campaigns?: Record<string, Campaign>;
  scorecards: Record<string, ScorecardDef>;
  scores: Record<string, Record<string, Score>>;
  /** Owner, location and next steps per entity, from the core. Older reports leave it out. */
  views?: Record<string, EntityViewFacts>;
  /** A portal with components: the federation keys its composed view gives each entity, written
   * once per entity in `pages` and found by the reporting portal's source path (`""` for itself,
   * `web/ui` for a nested component) and that portal's own entity id, with the results of the
   * scorecards that portal runs. `seikika report --tree` writes it; older reports leave it out. */
  federated?: {
    pages?: EntityViewFacts[];
    views?: Record<string, Record<string, { page: number; results?: EntityViewFacts["results"] }>>;
  };
  /** The page specs that ship with Seikika, by name (entity-pages.md §4). Older reports leave it out. */
  pageTemplates?: Record<string, import("./entity-page/types").PageSpec>;
  unassessed?: Record<string, string[]>;
  comparisons?: Record<string, Comparison>;
  repoRollup?: string[] | null;
  repoRollupsByCard?: Record<string, string[]>;
}

export interface CatalogAlias {
  source: string[];
  kind: string;
  from: string;
  to: string;
}

export interface EntitySource {
  source: string;
  original: string;
}

export type MetaDetail =
  | { kind: "Scorecard" | "Campaign" | "Track" | "Rubric"; name: string }
  | { kind: "Rule"; name: string; rule: string }
  | { kind: "Assessment" | "Action" };

export interface CatalogReport extends ReportData {
  metaDetails: Record<string, MetaDetail>;
  itemSources?: Record<string, string>;
  /** Original names and policies before qualification in the catalog. Never supplied by a child. */
  publishedCards?: Record<string, { name: string; definition: ScorecardDef }>;
  /** Each publication's own definitions, before the shared catalog picks one label per kind. */
  sourceKinds?: Record<string, Record<string, Kind>>;
}

export interface SharedStandard {
  title: string;
  version: string;
  role: "issuer" | "adopter";
  fingerprint: string;
  scorecards: string[];
}

export interface StandardStatus {
  standard: string;
  source: string;
  authority: boolean;
  localVersion: string;
  sourceVersion?: string;
  scorecards: string[];
  state: "current" | "version" | "definitions" | "unavailable";
  fleets?: Record<string, FleetComparison>;
}

export interface FleetComparison {
  asOf?: string;
  peers: [string, number][];
  subjects: { entity: string; local?: string; federal?: string }[];
}

export interface ActionInput {
  title?: string;
  description?: string;
  type?: string;
  enum?: (string | number | boolean)[];
  /** One label for each value of `enum`. */
  enumNames?: string[];
  default?: unknown;
  items?: ActionInput;
  /** The fields of a nested object. */
  properties?: Record<string, ActionInput>;
  required?: string[];
  pattern?: string;
  minLength?: number;
  maxLength?: number;
  minimum?: number;
  maximum?: number;
  minItems?: number;
  maxItems?: number;
  uniqueItems?: boolean;
  /** `textarea` gives a text several lines. A name the form does not know changes nothing. */
  "x-seikika-widget"?: string;
  "x-seikika-placeholder"?: string;
  /** The kinds of entity to suggest from the catalog. The value is an entity id, or any other text. */
  "x-seikika-entities"?: string[];
}

/** A test of inputs against constants. Parts given together must all hold. */
export interface ActionCondition {
  properties?: Record<string, { const?: unknown; enum?: unknown[]; not?: { const?: unknown; enum?: unknown[] } }>;
  required?: string[];
  allOf?: ActionCondition[];
  anyOf?: ActionCondition[];
  not?: ActionCondition;
}

interface ActionFields { properties?: Record<string, ActionInput>; required?: string[] }

/** The form-renderable subset of JSON Schema that an action's inputs keep to. */
export interface ActionInputs extends ActionFields {
  /** Fields that apply only while a condition holds. */
  allOf?: { if: ActionCondition; then?: ActionFields; else?: ActionFields }[];
  "x-seikika-sections"?: { title: string; description?: string; inputs: string[] }[];
}

export interface ReportAction {
  name: string;
  description?: string;
  kind: string;
  entities: string[];
  inputs?: ActionInputs | null;
  choices?: Record<string, Record<string, string[]>>;
  executor: string;
  scope?: string;
  approval?: string | null;
  permission?: string;
  verified?: boolean;
  portal?: { key: string; name?: string };
  source?: string;
  target?: string;
  previewOnly?: boolean;
  catalogId?: string;
}

/** A receiving portal's statement about this publication at report time. */
export interface Receipt {
  status?: string;
  error?: string;
  asOf?: string;
  acceptedAt?: string;
  maxStaleness?: string;
  transport?: string;
  commit?: string;
}

export interface ReportChild {
  key: string;
  title: string;
  commit?: string;
  digest?: string;
  error?: string;
  source?: Receipt;
  report?: ReportData;
}

export interface ReportEntity {
  fields: Record<string, unknown>;
  provenance?: Record<string, string>;
  provenanceIndex?: number;
  relations?: {
    in: { relation: string; from: string }[];
    out: { relation: string; to: string }[];
  };
}

/** Resolves the entities matching a server-side catalog filter at the displayed snapshot. */
export type CatalogFilter = (
  kind: string, expression: string, snapshot: ReportData["snapshot"], signal: AbortSignal,
) => Promise<ReadonlySet<string>>;
