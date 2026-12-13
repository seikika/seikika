/**
 * A kind's list filtered to the entities at one lowest level: the level its bar counts, each entity's
 * weakest across the scorecards that rate it. The address carries it as `?level=`, so a segment of a
 * level bar or a count under it links straight to those entities; the list shows it as an ordinary
 * filter condition on its Lowest level column, which the reader can change or remove like any other.
 */
import type { DataGridFilter } from "@seikika/ui/data-grid";

/** The id of the list's Lowest level column, which the condition filters. */
export const LOWEST = "lowest";

export const EVIDENCE = "level-evidence";
const states = ["Not assessed", "Provisional", "No pending checks at this level"] as const;

export function evidenceState(state?: string) {
  return state === "hollow" ? states[0] : state === "unrun" ? states[1] : states[2];
}

type Segment = { level: string; hollow?: boolean; unrun?: boolean };

/** A plain level total includes every segment. A split segment must keep its own population. */
export function segmentEvidence(parts: readonly Segment[], part?: Segment) {
  if (!part || !parts.some(other => other.level === part.level && (Boolean(other.hollow) !== Boolean(part.hollow) || Boolean(other.unrun) !== Boolean(part.unrun)))) return;
  return evidenceState(part.hollow ? "hollow" : part.unrun ? "unrun" : undefined);
}

export function evidenceOf(filters: readonly DataGridFilter[]) {
  const on = filters.filter(f => f.column === EVIDENCE);
  if (on.length === 1 && on[0].op === "is") return states.find(state => state === on[0].value);
}

/** The levels a lowest level can take, lowest first. */
export const LOWEST_LEVELS = ["none", "bronze", "silver", "gold"] as const;

/** `?level=unscored` lists the entities no scorecard has scored. */
export const UNSCORED = "unscored";

/** Whether `level` names a lowest level a list can filter to. */
export function isLowestLevel(level: string | undefined): level is string {
  return Boolean(level) && ((LOWEST_LEVELS as readonly string[]).includes(level!) || level === UNSCORED);
}

/** The condition that keeps the entities at `level`: an empty Lowest level for `unscored`. */
export function levelCondition(level: string): DataGridFilter {
  return level === UNSCORED ? { column: LOWEST, op: "empty" } : { column: LOWEST, op: "is", value: level };
}

/** `filters` with one condition on the lowest level, `level`, in place of any it had. */
export function withLevel(filters: readonly DataGridFilter[], level: string, evidence?: string): DataGridFilter[] {
  const others = filters.filter(f => f.column !== LOWEST && f.column !== EVIDENCE);
  if (!isLowestLevel(level)) return others;
  others.push(levelCondition(level));
  if (level !== UNSCORED && states.some(state => state === evidence)) others.push({ column: EVIDENCE, op: "is", value: evidence });
  return others;
}

/**
 * The level the filter keeps, when its only condition on the Lowest level column picks one level
 * (`is` a level, or `empty` for unscored); otherwise undefined, and the address carries no level.
 */
export function levelOf(filters: readonly DataGridFilter[]): string | undefined {
  const on = filters.filter(f => f.column === LOWEST);
  if (on.length !== 1) return undefined;
  const [f] = on;
  if (f.op === "empty") return UNSCORED;
  if (f.op === "is" && isLowestLevel(f.value?.trim())) return f.value!.trim();
  return undefined;
}

/**
 * The address of a kind's list at one level: its own list path with `level` set, keeping the rest of
 * `path`'s query. A list with a page of its own, such as tracks, has no level filter: its path as given.
 */
export function levelPath(path: string, level: string, evidence?: string): string {
  if (!path.startsWith("catalog/") || !isLowestLevel(level)) return path;
  const at = path.indexOf("?");
  const params = new URLSearchParams(at < 0 ? "" : path.slice(at + 1));
  params.set("level", level);
  if (evidence) params.set("evidence", evidence);
  else params.delete("evidence");
  return (at < 0 ? path : path.slice(0, at)) + "?" + params;
}

/** `query` (a route's) with `level` set, or removed when undefined, as a search string without `?`. */
export function queryWithLevel(query: object | undefined, level: string | undefined, evidence?: string): string {
  const params = new URLSearchParams(Object.entries(query ?? {}).filter((entry): entry is [string, string] => typeof entry[1] === "string"));
  if (level) params.set("level", level);
  else params.delete("level");
  if (level && evidence) params.set("evidence", evidence);
  else params.delete("evidence");
  return params.toString();
}
