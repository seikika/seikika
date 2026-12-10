/** A scorecard that rates catalog work, or one that rates a standard. */
export type StandardRole = "standard" | "meta";

/**
 * The part of the portal's own model a kind holds. Reports from `seikika report` mark each such kind
 * with its part (`kinds[kind].model`), worked out from the records that feed it.
 */
export type ModelPart = "portal" | "scorecard" | "rule" | "kind" | "field" | "connector" | "rubric" | "track" | "campaign" | "assessment";

/**
 * The model's kinds by the names the meta-scoring package gives them, for snapshots that predate
 * `kinds[kind].model` and for the entities a report adds for its own scorecards, tracks and campaigns.
 */
export const MODEL_KIND_NAMES: Readonly<Record<string, ModelPart>> = {
  Scorecard: "scorecard", Rule: "rule", Kind: "kind", Field: "field", PortalConnector: "connector",
  Rubric: "rubric", Track: "track", Campaign: "campaign", Assessment: "assessment",
};

/**
 * Kinds a meta-standard rates, by name: the portal's own model. A scorecard on any other kind rates
 * the work. Only a fallback: a report's `role` on each scorecard decides.
 */
export const META_SUBJECT_KINDS = Object.keys(MODEL_KIND_NAMES) as readonly string[];

/**
 * A report's kind definitions, enough to read which part of the model each one holds. `role: "meta"`
 * marks a kind that holds records about the standards, such as a package's waivers or findings,
 * without being part of the model.
 */
export type ModelKinds = Readonly<Record<string, { model?: string | null; role?: string | null; reserved?: boolean } | undefined>>;

/**
 * The part of the portal's own model a kind holds, or null for a kind of the work. A report marks
 * every kind it defines (`model: null` for the work's); a kind without the mark, from an older
 * report or added by the report itself, falls back to its name.
 */
export function modelPart(kind: string | undefined, kinds?: ModelKinds): ModelPart | null {
  if (!kind) return null;
  const def = kinds?.[kind];
  if (def && "model" in def) return (def.model as ModelPart | null | undefined) ?? null;
  return MODEL_KIND_NAMES[kind] ?? null;
}

/** Words and the sentence a reader sees beside the mark. */
export const ROLE = {
  standard: {
    label: "Standard",
    detail: "The level is about the work this scorecard rates, such as a page, a crate, or a skill.",
  },
  meta: {
    label: "Meta-standard",
    detail: "The level is about whether the standard is well-formed. Gold means well-formed, not that the work passed.",
  },
} as const;

/** One SVG shape in the role icon. The Vue mark and the report mark both draw these. */
export interface IconPart {
  /** `path` for the ladder. `rect` for the frame around a meta-standard. */
  tag: "path" | "rect";
  /** SVG attributes. `stroke` is `currentColor`, so the chip's text color draws the icon. */
  attrs: Record<string, string>;
}

const ladder = "M3.2 1.5v9M8.8 1.5v9M3.2 3.6h5.6M3.2 6h5.6M3.2 8.4h5.6";
const framed = "M4 3.2v5.6M8 3.2v5.6M4 4.6h4M4 6h4M4 7.4h4";

/** A ladder for a standard. The same ladder inside a frame for a meta-standard. */
export const ROLE_ICON: Record<StandardRole, IconPart[]> = {
  standard: [{
    tag: "path",
    attrs: { d: ladder, fill: "none", stroke: "currentColor", "stroke-width": "1.3", "stroke-linecap": "round" },
  }],
  meta: [
    { tag: "rect", attrs: { x: "1.2", y: "1.2", width: "9.6", height: "9.6", rx: "1.6", fill: "none", stroke: "currentColor", "stroke-width": "1.2" } },
    { tag: "path", attrs: { d: framed, fill: "none", stroke: "currentColor", "stroke-width": "1.1", "stroke-linecap": "round" } },
  ],
};

/** Enough of a scorecard to tell a standard from a meta-standard. Comparisons are neither. */
export interface ScorecardShape {
  /** The catalog kind this scorecard rates, when it has a concrete target. */
  kind?: string;
  /** The role the report gives it. Trait scorecards can specify it without a concrete kind. */
  role?: StandardRole | string | null;
  /** Set when the scorecard compares products. Those cards have no role. */
  compare?: unknown;
}

/** The role of one scorecard. A comparison is neither a standard nor a meta-standard. */
export function scorecardRole(card: ScorecardShape | undefined): StandardRole | null {
  if (!card || card.compare) return null;
  if (card.role === "meta" || card.role === "standard") return card.role;
  if (!card.kind) return null;
  return MODEL_KIND_NAMES[card.kind] ? "meta" : "standard";
}

/** The role of a scorecard or rule entity id. Other catalog ids have no role. */
export function roleFromId(scorecards: Record<string, ScorecardShape | undefined>, id: string): StandardRole | null {
  const bare = id.replace(/^@+/, "");
  const scorecard = /^scorecard:[^/]+\/(.+)$/.exec(bare);
  const rule = /^rule:[^/]+\/([^/]+)\//.exec(bare);
  const name = scorecard?.[1] ?? rule?.[1];
  if (!name) return null;
  return scorecardRole(scorecards[name]);
}

/** The role of a catalog entity, preferring the meta-catalog name when the id was rewritten. */
export function roleForEntity(
  data: { scorecards?: Record<string, ScorecardShape | undefined>; metaDetails?: Record<string, { kind?: string; name?: string } | undefined> },
  id: string,
): StandardRole | null {
  const meta = data.metaDetails?.[id];
  const cards = data.scorecards ?? {};
  if ((meta?.kind === "Scorecard" || meta?.kind === "Rule") && meta.name) return scorecardRole(cards[meta.name]);
  return roleFromId(cards, id);
}

/**
 * Kinds in the portal's own model, by name. The same list as {@link META_SUBJECT_KINDS}: a scorecard
 * on any model kind, tracks and campaigns included, is a meta-standard.
 */
export const META_KINDS = META_SUBJECT_KINDS;

/**
 * Whether a catalog kind is part of the portal's own model rather than the work. Pass the report's
 * `kinds` so its own marks decide; without them the kind's name does. The kinds the core declares in
 * every portal (`reserved`), such as actions, users and groups, are the platform's own and are listed
 * with the model, so an operator finds every tool of the platform in the meta-catalog. A reserved
 * kind the core marks `role: "standard"`, such as `Language` or `Unit`, describes the work and is
 * listed with it.
 */
export function kindRole(kind: string | undefined, kinds?: ModelKinds): StandardRole | null {
  if (!kind) return null;
  const def = kinds?.[kind];
  if (def?.role === "meta") return "meta";
  if (def?.role === "standard") return modelPart(kind, kinds) ? "meta" : "standard";
  if (def?.reserved) return "meta";
  return modelPart(kind, kinds) ? "meta" : "standard";
}

/**
 * The role of a collection of scorecards, such as a track or a campaign: `meta` when every scorecard
 * with a role is a meta-standard, `standard` when every one is a standard, otherwise `null`.
 */
export function collectionRole(cards: (ScorecardShape | undefined)[]): StandardRole | null {
  const roles = new Set(cards.map(scorecardRole).filter(role => role !== null));
  return roles.size === 1 ? [...roles][0] : null;
}
