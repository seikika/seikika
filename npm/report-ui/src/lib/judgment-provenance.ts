import type { ProvenanceNode, ProvenanceTrace } from "@seikika/ui/components/ValueProvenance.vue";
import { reviewQualification, rubricTitle, runDate, verdictLabel, type AssessmentRun } from "./assessments";
import { evidenceItems, noReviewYet } from "./entity-scores";
import { isRedacted } from "./field-provenance";
import { enc } from "./href";
import { hrefTo } from "./nav";
import type { CatalogReport, Link, ReportData, Rubric, Score } from "../types";

function publication(data: ReportData, key?: string) {
  const source = key ? data.sources?.[key] : undefined;
  if (key && !source) return { label: "Publication unavailable", detail: undefined };
  const label = source?.title ?? data.portal;
  const snapshot = source?.snapshot ?? (!source || source.local ? data.snapshot : undefined);
  const publisher = source && !source.local ? `Published by ${label}. Displayed in ${data.portal}.` : `Published by ${label}.`;
  const revision = snapshot != null ? `Snapshot ${snapshot}` : source?.commit && `Commit ${source.commit}`;
  return { label, detail: [publisher, revision].filter(Boolean).join(" ") };
}

function recordedText(value: unknown) {
  if (isRedacted(value) || value == null) return undefined;
  if (typeof value === "string") return value.trim() || undefined;
  if (typeof value === "number") return value.toLocaleString("en", { maximumSignificantDigits: 21 });
  return JSON.stringify(value);
}

function preview(text: string) {
  return text.length > 160 ? text.slice(0, 159) + "…" : text;
}

/** Use the publication that supplied this scorecard row, including scores on an aliased entity. */
export function ruleTrace(data: ReportData, card: string, name: string, score: Score, awaitingReview = false): ProvenanceTrace | undefined {
  const definition = data.scorecards[card];
  const rule = definition?.rules[name];
  const outcome = score.rules?.[name];
  if (!rule || !outcome) return undefined;
  const items = evidenceItems(score, name).map(recordedText).filter((item): item is string => Boolean(item));
  const absent = awaitingReview || (outcome === "fail" && noReviewYet(rule, items));
  const unrun = absent || outcome === "unknown" || outcome === "skipped";
  const result = absent ? "Awaiting review" : ruleOutcome(outcome);
  const published = publication(data, (data as Partial<CatalogReport>).itemSources?.[card]);
  const waiver = outcome === "waived" ? "The check failed. An active waiver changed the recorded outcome." : undefined;
  const standard = definition.standard ?? Object.values(data.sharedStandards ?? {}).find(item => item.scorecards.includes(card));
  return {
    presentation: "judgment",
    sources: unrun ? [] : ruleEvidence(score, name, rule.unit, items),
    operation: {
      label: published.label,
      summary: [published.detail, waiver].filter(Boolean).join(" "),
      detail: unrun && !items.length ? "The publication includes no observation for this check." : undefined,
      items: unrun ? items : undefined,
    },
    definition: {
      label: standard?.title ?? definition.title ?? rubricTitle(card),
      value: standard && `Version ${standard.version}`,
      summary: rule.check,
      detail: [definition.owner && `Scorecard owner ${definition.owner}`, rule.level && `Required for ${rule.level}`].filter(Boolean).join(" · "),
      href: hrefTo("rule/" + enc(card) + "/" + enc(name)),
      linkLabel: "View rule definition",
    },
    result: { label: "Rule result", value: result },
  };
}

function ruleOutcome(outcome: string) {
  if (outcome === "unknown") return "Not run";
  return rubricTitle(outcome);
}

function ruleEvidence(score: Score, name: string, unit: string | null | undefined, items: string[]): ProvenanceNode[] {
  const value = recordedText(score.values?.[name]);
  const measure = recordedText(score.measures?.[name]);
  const sources: ProvenanceNode[] = [];
  if (value !== undefined) sources.push({ label: "Recorded value", value: unit ? value + " " + unit : value });
  else if (measure !== undefined) sources.push({ label: "Recorded measure", value: measure, detail: "Measure published for this rule result." });
  if (items.length) sources.push({ label: "Recorded evidence", summary: preview(items[0]), items });
  return sources;
}

export function assessmentTrace(data: ReportData, run: AssessmentRun, links: Link[], rubric?: Rubric): ProvenanceTrace {
  const published = publication(data, data.entitySources?.[run.id]?.source);
  const assessor = run.assessor ?? "Assessor unavailable";
  const date = run.at && runDate(run.at);
  const references = [...new Set([...run.citations, ...links.map(link => link.url)])];
  const record = run.path && { label: "Assessment record", summary: run.path };
  const cites = references.length ? {
    label: "Cited evidence", summary: preview(references[0]), items: references,
    href: links[0]?.url, linkLabel: "Open cited evidence",
  } : undefined;
  return {
    presentation: "judgment",
    sources: [...(record ? [record] : []), ...(cites ? [cites] : [])],
    operation: {
      label: assessor, value: date,
      summary: published.detail,
      detail: record || cites ? run.summary : "The publication includes no record path, citations, or evidence links.",
    },
    definition: assessmentDefinition(run, rubric),
    result: {
      label: run.isReview ? "Review verdict" : "Assessment verdict", value: verdictLabel(run.verdict),
      summary: reviewQualification(run),
      detail: run.reviewProvenance?.stale ? "The assessment changed after this review." : undefined,
    },
  };
}

function assessmentDefinition(run: AssessmentRun, rubric?: Rubric): ProvenanceNode {
  const revision = run.rubricHash;
  const matched = Boolean(revision && revision === rubric?.rubricHash);
  const href = run.rubricId ? hrefTo("rubric/" + enc(run.rubricId)) : undefined;
  const summary = !revision ? "Recorded rubric revision unavailable."
    : matched ? "The published rubric matches the recorded revision."
      : rubric?.rubricHash ? "The current rubric has a different revision." : "The recorded definition is unavailable in this snapshot.";
  return {
    label: run.rubricName ? rubricTitle(run.rubricName) + " rubric" : "Rubric unavailable",
    value: revision && "Revision " + revision.slice(0, 12), summary,
    detail: revision, href, linkLabel: matched ? "View rubric definition" : "View current rubric",
  };
}
