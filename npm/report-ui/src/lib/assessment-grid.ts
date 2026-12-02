import type { DataGridColumn } from "@seikika/ui/data-grid";
import { reviewQualification, rubricTitle, runDate, runOrder, verdictLabel, type AssessmentRun } from "./assessments";

/** One published assessment run prepared for the data grid. */
export interface AssessmentGridRow {
  /** Canonical run id. */
  id: string;
  /** Subject title, or the run id when no subject was published. */
  subject: string;
  /** In-page destination for the run. */
  href: string;
  /** Review scope, qualification, or subject id under the title. */
  context?: string;
  /** Rubric title. */
  rubric: string;
  /** Publisher title. Local runs say this portal. */
  publisher: string;
  /** Assessor name or kind. Empty when unpublished. */
  assessor: string;
  /** Result words, including a recorded qualifier. */
  result: string;
  /** Badge key: the verdict, or `recorded` when a review qualifier leads. */
  resultStatus: string;
  /** Stable result group. Recorded results stay separate from current ones. */
  resultKey: string;
  /** Stale or same-assessor note. Empty when the run has none. */
  review: string;
  /** Formatted instant. */
  when: string;
  /** Sort key for `when`. Missing when the run has no usable instant. */
  whenSort?: number;
  /** Original instant for the time element. */
  whenValue?: string;
}

/** Leaf identity used by the grid's row model. */
export function assessmentRowKey(row: AssessmentGridRow) {
  return row.id;
}

/** Columns for the run list. Assessor and publisher start visible so a reader can group by them. */
export function assessmentColumns(rows: AssessmentGridRow[]): DataGridColumn<AssessmentGridRow>[] {
  const review = rows.some(row => row.review);
  const published = rows.some(row => row.publisher !== "This portal");
  return [
    {
      id: "subject", header: "Subject", group: "Run", size: 200, groupable: false,
      value: row => row.subject, href: row => row.href, context: row => row.context,
    },
    {
      id: "rubric", header: "Rubric", group: "Run", size: 150,
      value: row => row.rubric,
    },
    {
      id: "result", header: "Result", group: "Outcome", size: 130,
      value: row => row.result, groupKey: row => row.resultKey,
      presentation: "status", status: row => row.resultStatus,
    },
    {
      id: "review", header: "Review", group: "Outcome", size: 160, visible: review,
      value: row => row.review,
      presentation: "status", status: () => "unknown",
    },
    {
      id: "when", header: "When", group: "Recorded", size: 140, sortDescFirst: true,
      value: row => row.when, sortValue: row => row.whenSort, time: row => row.whenValue,
    },
    {
      id: "assessor", header: "Assessor", group: "Recorded", size: 140,
      value: row => row.assessor, groupKey: row => row.assessor,
      groupLabel: key => key ? String(key) : "Assessor unavailable",
    },
    {
      id: "publisher", header: "Publisher", group: "Recorded", size: 150, visible: published,
      value: row => row.publisher,
    },
  ];
}

/** Flat run rows in the order `assessmentIndex` already sorted, newest first. */
export function assessmentRows(runs: AssessmentRun[], href: (id: string) => string): AssessmentGridRow[] {
  return runs.map(run => {
    const qualification = reviewQualification(run);
    const label = verdictLabel(run.verdict);
    const recorded = Boolean(qualification);
    const stamp = run.at ? runOrder(run.at) : undefined;
    const scope = run.isReview ? (run.reviewProvenance?.stale ? "Historical review" : "Review") : "";
    const identity = run.subject && run.subject !== run.subjectTitle ? run.subject : "";
    const context = [scope, identity].filter(Boolean).join(" · ");
    return {
      id: run.id,
      subject: run.subjectTitle || run.id,
      href: href(run.id),
      context: context || undefined,
      rubric: run.rubricName ? rubricTitle(run.rubricName) : "Rubric unavailable",
      publisher: run.source || "This portal",
      assessor: run.assessor || "",
      result: recorded ? "Recorded " + label : label,
      resultStatus: recorded ? "recorded" : run.verdict,
      resultKey: recorded ? "recorded:" + run.verdict : run.verdict,
      review: qualification || "",
      when: run.at ? runDate(run.at) : "Date unavailable",
      whenSort: stamp != null && Number.isFinite(stamp) ? stamp : undefined,
      whenValue: run.at,
    };
  });
}
