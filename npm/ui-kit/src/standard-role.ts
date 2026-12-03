/** A scorecard that rates catalog work, or one that rates a standard. */
export type StandardRole = "standard" | "meta";

/**
 * Kinds a meta-standard rates. These are the portal's own standards and the
 * model those standards read. A scorecard on any other kind rates the work.
 */
export const META_SUBJECT_KINDS = ["Rule", "Scorecard", "Kind", "Field", "PortalConnector", "Rubric", "Assessment"] as const;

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
  /** The catalog kind this scorecard rates. A missing kind has no role. */
  kind?: string;
  /** Set when the scorecard compares products. Those cards have no role. */
  compare?: unknown;
}

/** The role of one scorecard. A comparison is neither a standard nor a meta-standard. */
export function scorecardRole(card: ScorecardShape | undefined): StandardRole | null {
  if (!card?.kind || card.compare) return null;
  return (META_SUBJECT_KINDS as readonly string[]).includes(card.kind) ? "meta" : "standard";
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
 * Kinds in the portal's own model: what meta-standards rate, plus the tracks and campaigns that
 * organize standards. Catalogs and indexes mark and separate these from the work's kinds.
 */
export const META_KINDS = [...META_SUBJECT_KINDS, "Track", "Campaign"] as const;

/** Whether a catalog kind is part of the portal's own model rather than the work. */
export function kindRole(kind: string | undefined): StandardRole | null {
  if (!kind) return null;
  return (META_KINDS as readonly string[]).includes(kind) ? "meta" : "standard";
}

/**
 * The role of a collection of scorecards, such as a track or a campaign: `meta` when every scorecard
 * with a role is a meta-standard, `standard` when every one is a standard, otherwise `null`.
 */
export function collectionRole(cards: (ScorecardShape | undefined)[]): StandardRole | null {
  const roles = new Set(cards.map(scorecardRole).filter(role => role !== null));
  return roles.size === 1 ? [...roles][0] : null;
}
