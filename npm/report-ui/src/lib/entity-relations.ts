import type { CatalogReport } from "../types";
import { fieldValue } from "./kind-display";
import { relationLabel, type RelationLabels } from "./relation-labels";

export interface RelationGroup {
  key: string;
  label: string;
  direction: "incoming" | "outgoing";
  peers: string[];
  /** One visible outgoing peer, with no declaration that this is a collection. */
  single: boolean;
  /** A field whose displayed reference already represents this edge. */
  field?: string;
}

export function relationshipPeerName(data: CatalogReport, id: string): string {
  const overview = data.entityOverview?.[id];
  const name = [overview?.title, overview?.displayName, overview?.name].find(value => typeof value === "string" && value.trim());
  return typeof name === "string" ? name : data.entitySources?.[id]?.original ?? id;
}

export function catalogObservations(data: CatalogReport, id: string) {
  return [
    { original: id, source: undefined, detail: data.entities?.[id] },
    ...(data.entityObservations?.[id] ?? []),
  ];
}

/** Keep observations separate: the same kind can have different declarations in different portals. */
export function relationshipObservations(data: CatalogReport, id: string, kind: string, labels?: RelationLabels) {
  const primary = data.entitySources?.[id]?.source;
  return catalogObservations(data, id).map(entry => {
    const source = entry.source ?? primary;
    const catalog = source && data.sources?.[source]?.repository ? data.sources[source].parent : source;
    const definition = ((catalog && data.sourceKinds?.[catalog]) || data.kinds)?.[kind];
    const groups = new Map<string, { direction: RelationGroup["direction"]; relation: string; label: string; peers: Set<string> }>();
    function add(direction: RelationGroup["direction"], relation: string, peer: string) {
      const key = JSON.stringify([direction, relation]);
      const group = groups.get(key);
      if (group) {
        group.peers.add(peer);
        return;
      }
      const label = relationLabel({ direction, relation }, labels);
      if (label !== false) groups.set(key, { direction, relation, label, peers: new Set([peer]) });
    }
    for (const edge of entry.detail?.relations?.in ?? []) add("incoming", edge.relation, edge.from);
    for (const edge of entry.detail?.relations?.out ?? []) add("outgoing", edge.relation, edge.to);
    return { ...entry, groups: [...groups].map(([key, { direction, relation, label, peers }]): RelationGroup => {
      const single = direction === "outgoing" && peers.size === 1 && definition?.relations?.[relation]?.many !== true;
      const peer = [...peers];
      const names = relation === "ownedBy" ? [relation, "owner", "ownership.owner"] : [relation];
      const field = single ? names.find(name => {
        const value = fieldValue(entry.detail?.fields, name);
        return typeof value === "string" && (value === peer[0] || value === data.entitySources?.[peer[0]]?.original);
      }) : undefined;
      return { key, direction, label, peers: peer, single, field };
    }) };
  });
}

export type RelationshipObservations = ReturnType<typeof relationshipObservations>;
