import { targetKinds } from "./scorecard-target";
import type { CatalogReport, FleetComparison, ReportChild, ReportData, Score, SharedStandard, StandardStatus } from "../types";

function observedLevel(score?: Score) {
  if (!score) return "unscored";
  const rules = Object.values(score.rules ?? {});
  return score.level === "none" && rules.length && rules.every(rule => rule === "unknown")
    ? "unverified" : score.level;
}

/** Keep peer counts separate from local scores and exclude the team's linked repositories. */
function fleet(local: ReportData, federal: ReportData, card: string, aliases: Map<string, string>, asOf?: string): FleetComparison {
  const localScores = local.scores[card] ?? {};
  const federalScores = federal.scores[card] ?? {};
  const repositories = new Set(targetKinds(federal.scorecards[card]).flatMap(kind => federal.catalog[kind] ?? []));
  const subjects = [...aliases].filter(([peer, id]) => repositories.has(peer) && Object.hasOwn(localScores, id))
    .map(([peer, entity]) => ({ entity, local: observedLevel(localScores[entity]), federal: observedLevel(federalScores[peer]) }));
  const peers = new Map<string, number>();
  for (const id of repositories) {
    if (aliases.has(id)) continue;
    const level = observedLevel(federalScores[id]);
    peers.set(level, (peers.get(level) ?? 0) + 1);
  }
  const levels = [...(federal.scorecards[card]?.levels ?? [])].reverse().concat("none", "unverified", "skipped", "unscored");
  return { subjects, peers: [...peers].sort(([a], [b]) => levels.indexOf(a) - levels.indexOf(b)), asOf };
}

function compatibility(local: SharedStandard, remote: SharedStandard | undefined, source: ReportChild["source"],
  visibleCards: boolean): StandardStatus["state"] {
  if (!remote || source?.status !== "fresh" || source.error) return "unavailable";
  if (local.version !== remote.version) return "version";
  if (local.fingerprint !== remote.fingerprint) return "definitions";
  return visibleCards ? "current" : "unavailable";
}

/** Interpret direct publication links declared by the receiving portal. */
export function examineStandards(parent: ReportData, out: CatalogReport, child: ReportChild, source: string,
  published: ReportData | undefined, aliases: Map<string, string>) {
  const withheld = new Set<string>();
  let authoritySource = false;
  for (const [id, links] of Object.entries(parent.standardLinks ?? {})) {
    const authority = links.authority === child.key;
    const local = parent.sharedStandards?.[id];
    if (!local || !authority && !links.adopters.includes(child.key)) continue;
    authoritySource ||= authority;
    out.sources![source].standardRole = authority ? "issuer" : "adopter";
    const remote = published?.sharedStandards?.[id];
    const expected = authority ? "issuer" : "adopter";
    const known = remote?.role === expected;
    const asOf = child.source?.asOf;
    const observable = !authority || typeof asOf === "string" && Number.isFinite(Date.parse(asOf))
      && local.scorecards.every(card => published?.scorecards[card]?.kind === parent.scorecards[card]?.kind && published?.scorecards[card]?.trait === parent.scorecards[card]?.trait && published?.scores[card]);
    const state = compatibility(local, known ? remote : undefined, child.source, observable);
    const status: StandardStatus = { standard: local.title, source, authority, state,
      localVersion: local.version, sourceVersion: known ? remote.version : undefined, scorecards: local.scorecards };
    if (authority && state === "current" && published) {
      status.fleets = Object.fromEntries(local.scorecards.map(card => [card, fleet(parent, published, card, aliases, asOf)]));
    }
    (out.standardStatuses ??= []).push(status);
    if (!authority && known && published) {
      for (const card of remote.scorecards) {
        if (local.scorecards.includes(card) && Object.keys(published.scores[card] ?? {}).every(id => aliases.has(id))) {
          withheld.add(card);
        }
      }
    }
  }
  return { authoritySource, withheld };
}

export function standardOrigin(data: ReportData, card: string) {
  const shared = Object.values(data.sharedStandards ?? {}).find(standard => standard.scorecards.includes(card));
  return shared && `Federal standard · ${shared.title} ${shared.version}`;
}
