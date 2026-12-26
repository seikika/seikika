import { inject, type ComputedRef, type InjectionKey } from "vue";
import { kindRole, type StandardRole } from "@seikika/ui/standard-role";
import type { CatalogReport } from "../types";
import { hasBothRoles, sideOf } from "./roles";

/** A section the host adds to the rail, opened at `#<id>`. */
export interface HostTab {
  /** Route name, one of the host's extra views or a report route such as `actions`. */
  id: string;
  /** Words the reader sees. */
  label: string;
  /** Where it goes: with the catalog, with the standards, or with what operators run. */
  group: "portal" | "standards" | "admin";
  /** A number beside the label, such as unread notifications. `100+` says there are more. */
  count?: number | string;
  /** What the number counts, for a reader who hears it: `unread`. */
  counts?: string;
}

/**
 * Whether the app is a portal people work in rather than a published report. A workspace starts from
 * the reader's own entities, and keeps the portal's own model apart from the catalog even when it has no
 * scorecards.
 */
export const workspaceKey: InjectionKey<ComputedRef<boolean>> = Symbol("workspace");

/** Whether the surrounding app is a workspace. A component drawn alone is not in one. */
export function useWorkspace(): () => boolean {
  const workspace = inject(workspaceKey, undefined);
  return () => workspace?.value ?? false;
}

/** How many of the portal's sources have not been read yet, so that an empty page does not read as an answer. */
export const readingKey: InjectionKey<ComputedRef<number>> = Symbol("reading");

export function useReading(): () => number {
  const reading = inject(readingKey, undefined);
  return () => reading?.value ?? 0;
}

/** People look teams and colleagues up in the catalog, though the core declares both kinds. */
const PEOPLE = new Set(["Group", "User"]);

/** The side of the catalog that lists a kind: the work's, or the portal's own model. */
export function catalogSide(kind: string | undefined, kinds: CatalogReport["kinds"], workspace: boolean): StandardRole {
  return workspace && kind && PEOPLE.has(kind) ? "standard" : sideOf(kindRole(kind, kinds));
}

/** Whether the catalog is split in two. A public catalog never is. */
export function splitCatalog(data: CatalogReport, workspace: boolean): boolean {
  return !data.publicCatalog && (workspace || hasBothRoles(data));
}

/** Whether anything in the portal rates, or plans to rate, the work. */
export function hasStandards(data: CatalogReport): boolean {
  return [data.scorecards, data.campaigns, data.tracks, data.rubrics].some(items => Object.keys(items ?? {}).length > 0);
}

/** The kinds that describe the portal itself: its scorecards, rules and kinds. Readers of a workspace did not build one. */
export const modelTitle = (workspace: boolean) => workspace ? "Portal setup" : "Meta-catalog";
