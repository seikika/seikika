/** Where an entity takes part: its writing review, and the campaigns and tracks that include it. */
import type { ReportData } from "../types";
import { assessmentIndex } from "./assessments";
import { writingLabels, writingState } from "./writing-review";

export function entityContext(data: ReportData, id: string) {
  const state = writingState(data.entities?.[id]?.fields);
  let editorial: { label: string; rubric?: string; run?: string } | undefined;
  if (state) {
    const source = data.entitySources?.[id]?.source ?? "local";
    const rubric = assessmentIndex(data).rubrics.find(item => item.definition.name === "writing-quality"
      && (data.entitySources?.[item.id]?.source ?? "local") === source);
    const run = rubric?.runs.find(item => item.subjectId === id);
    editorial = { label: writingLabels[state], rubric: rubric?.id, run: run?.id };
  }
  const campaigns = Object.entries(data.campaigns ?? {}).filter(([, campaign]) => campaign.entities?.[id]);
  const scorecardTracks = Object.entries(data.scorecards).flatMap(([name, card]) =>
    data.scores[name]?.[id] && card.track ? [card.track] : []);
  const names = new Set([...scorecardTracks, ...campaigns.map(([, campaign]) => campaign.track)]);
  const tracks = [...names].filter((name): name is string => Boolean(name && data.tracks?.[name]));
  return { editorial, campaigns, tracks };
}

/** Whether the context block has anything to show. */
export function hasEntityContext(data: ReportData, id: string): boolean {
  const c = entityContext(data, id);
  return Boolean(c.editorial || c.campaigns.length || c.tracks.length);
}
