/**
 * What the code is written in, read from the core's Language and Unit entities
 * (D01M9CRSW2S96VQCG91H9CDSGZN): the repository's mix for the overview, and the languages of one
 * entity for its page, whether it is a language, a unit, or the crate or package a unit is.
 */
import type { SharePart } from "@seikika/ui/share-bar";
import type { CatalogReport, ReportData } from "../types";
import { hrefTo } from "./nav";
import { catalogEntityPath, kindListPath } from "./routes";

/** One language as readers see it. */
export interface LanguageMark {
  id: string;
  /** Linguist's name, such as `C++`. */
  label: string;
  /** Linguist's colour, `#RRGGBB`, if it has one. */
  color?: string;
  /** Its share of the code, if it counts toward the share (programming and markup). */
  share?: number;
  href: string;
}

const str = (v: unknown) => typeof v === "string" && v.trim() ? v : undefined;
const num = (v: unknown) => typeof v === "number" && Number.isFinite(v) ? v : undefined;

/** The language `id` as a mark, or undefined when the report holds no such entity. */
export function languageMark(data: CatalogReport, id: string): LanguageMark | undefined {
  const f = data.entities?.[id]?.fields;
  if (!f) return undefined;
  return { id, label: str(f.name) ?? id.replace(/^language:/, ""), color: str(f.color), share: num(f.share), href: hrefTo(catalogEntityPath(data, id)) };
}

/** Every language with a share of the code, as parts of the whole, largest first. */
export function languageParts(data: CatalogReport): SharePart[] {
  return (data.catalog.Language ?? [])
    .map(id => languageMark(data, id))
    .filter((m): m is LanguageMark & { share: number } => Boolean(m && m.share && m.share > 0))
    .sort((a, b) => b.share - a.share)
    .map(({ label, share, color, href }) => ({ label, share, color, href }));
}

/** Where the Language list is. */
export function languagesHref(data: ReportData): string {
  return hrefTo(kindListPath("Language", undefined, data.kinds));
}

/** The languages that count and those that don't, and how many files no profile covers. */
export function languageTotals(data: CatalogReport) {
  const ids = data.catalog.Language ?? [];
  let unprofiled = 0;
  let ungoverned = 0;
  for (const id of ids) {
    const f = data.entities?.[id]?.fields ?? {};
    const files = num(f.ungovernedFiles) ?? 0;
    if (f.profiled !== true && files > 0) {
      unprofiled++;
      ungoverned += files;
    }
  }
  return { languages: ids.length, unprofiled, ungoverned };
}

/** What one entity is written in: its unit, if any, and its languages, most bytes first. */
export interface WrittenIn {
  /** The unit the languages come from, when the entity is not a unit itself. */
  unit?: { id: string; href: string };
  /** The unit's primary language: the programming or markup language with the most bytes. */
  primary?: string;
  languages: LanguageMark[];
}

/**
 * The languages of a unit, or of the entity a unit names as its `subject`, such as
 * `crate:seikika-cli`. Undefined for any other entity, a language included.
 */
export function writtenIn(data: CatalogReport, id: string): WrittenIn | undefined {
  const entities = data.entities ?? {};
  const unitId = (data.catalog.Unit ?? []).includes(id)
    ? id
    : (data.catalog.Unit ?? []).find(u => entities[u]?.fields?.subject === id);
  if (!unitId) return undefined;
  const f = entities[unitId]?.fields ?? {};
  const ids = Array.isArray(f.languages) ? f.languages.filter((l): l is string => typeof l === "string") : [];
  const languages = ids.map(l => languageMark(data, l)).filter((m): m is LanguageMark => Boolean(m));
  if (!languages.length) return undefined;
  return {
    unit: unitId === id ? undefined : { id: unitId, href: hrefTo(catalogEntityPath(data, unitId)) },
    primary: str(f.primaryLanguage),
    languages,
  };
}
