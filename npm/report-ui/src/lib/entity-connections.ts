import type { CatalogReport } from "../types";
import { relationshipObservations, relationshipPeerName, type RelationGroup } from "./entity-relations";
import { entitySourceKeys, sourceLabel } from "./federation";
import { lineage } from "./explore";
import { enc } from "./href";
import { kindTitle } from "./kind-title";
import { hrefTo } from "./nav";

export function entityMapHref(id: string, scope?: string, origin?: string): string {
  const params = new URLSearchParams({ view: "map" });
  if (scope !== undefined) params.set("scope", scope);
  if (origin) params.set("entity", origin);
  return hrefTo("entity/" + enc(id) + "?" + params);
}

export interface Connection {
  key: string;
  direction: RelationGroup["direction"];
  relation: string;
  /** From the page's entity: "Used directly by" on an arrow that comes in. */
  label: string;
  /** Along the arrow, from its start to its end: "Depends on". */
  arrow: string;
  peer: string;
  name: string;
  kind: string;
  source: string;
}

/** The direct, visible incident edges in this snapshot, then what is reached over several relations. Each publication supplies its own labels. */
export function entityConnections(data: CatalogReport, id: string, kinds: Record<string, string>, scope?: string) {
  const scoped = Boolean(scope && data.sources?.[scope]);
  const inScope = (source?: string) => !scoped || source === scope
    || Boolean(source && scope !== "local" && lineage(data, source).includes(scope!));
  const observations = relationshipObservations(data, id, kinds[id], definition => definition?.display?.relations);
  const edges = new Map<string, Connection>();
  const unavailable = new Set<string>();
  let published = false;
  for (const observation of observations) {
    const source = observation.source ?? data.entitySources?.[id]?.source;
    if (!inScope(source)) continue;
    const publication = sourceLabel(data, source) || data.portal;
    if (!observation.detail?.relations) {
      unavailable.add(publication);
      continue;
    }
    published = true;
    for (const group of observation.groups) {
      for (const peer of group.peers) {
        if (!Object.hasOwn(kinds, peer) || (scoped && !entitySourceKeys(data, peer).some(inScope))) continue;
        const key = JSON.stringify([source, group.relation, group.direction === "incoming" ? peer : id, group.direction === "incoming" ? id : peer]);
        edges.set(key, { key, direction: group.direction, relation: group.relation, label: group.label,
          arrow: group.forward ?? group.label, peer,
          name: relationshipPeerName(data, peer, source), kind: kindTitle(data, kinds[peer]), source: publication });
      }
    }
  }
  return { edges: [...edges.values()].sort((a, b) => Number(a.relation.includes("/")) - Number(b.relation.includes("/"))
    || a.relation.localeCompare(b.relation)
    || a.name.localeCompare(b.name) || a.source.localeCompare(b.source) || a.peer.localeCompare(b.peer)),
    published, unavailable: [...unavailable] };
}
