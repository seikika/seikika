import { reviewTitle } from "@seikika/ui/entity";
import type { CatalogReport, Kind } from "../types";
import { fieldValue } from "./kind-display";
import { kindTitle } from "./kind-title";
import { relationLabel, type RelationLabels } from "./relation-labels";

export interface RelationGroup {
  key: string;
  label: string;
  relation: string;
  direction: "incoming" | "outgoing";
  peers: string[];
  /** One visible outgoing peer, with no declaration that this is a collection. */
  single: boolean;
  /** A field whose displayed reference already represents this edge. */
  field?: string;
}

/** `crate:api` as `api`, as the heading of its own page has it. The kind is shown beside the name. */
const withoutKind = (id: string) => id.slice(id.indexOf(":") + 1) || id;

export function relationshipPeerName(data: CatalogReport, id: string, source?: string): string {
  const observation = source ? data.entityObservations?.[id]?.find(entry => entry.source === source) : undefined;
  const overview = observation?.overview ?? data.entityOverview?.[id];
  const name = [overview?.title, overview?.displayName, overview?.name].find(value => typeof value === "string" && value.trim());
  return typeof name === "string" ? name : reviewTitle(id, data.entities?.[id]?.fields ?? {}, subject => relationshipPeerName(data, subject)) ?? withoutKind(observation?.original ?? data.entitySources?.[id]?.original ?? id);
}

/** Names a reference to a catalog entity, or nothing when the report holds no such entity. */
export function entityNamer(data: CatalogReport): (id: string) => string | undefined {
  return id => data.entities?.[id] || data.entityOverview?.[id] ? relationshipPeerName(data, id) : undefined;
}

export function catalogObservations(data: CatalogReport, id: string) {
  return [
    { original: id, source: undefined, detail: data.entities?.[id] },
    ...(data.entityObservations?.[id] ?? []),
  ];
}

/** Keep observations separate: the same kind can have different declarations in different portals. */
export function relationshipObservations(data: CatalogReport, id: string, kind: string, labels?: RelationLabels | ((kind?: Kind) => RelationLabels | undefined)) {
  const primary = data.entitySources?.[id]?.source;
  const kindOf = peerKinds(data);
  return catalogObservations(data, id).map(entry => {
    const source = entry.source ?? primary;
    const catalog = source && data.sources?.[source]?.repository ? data.sources[source].parent : source;
    const definitions = (catalog && data.sourceKinds?.[catalog]) || data.kinds;
    const definition = definitions?.[kind];
    const displayLabels = typeof labels === "function" ? labels(definition) : labels;
    const groups = new Map<string, { direction: RelationGroup["direction"]; relation: string; named: boolean; label: string; peers: Set<string> }>();
    function add(direction: RelationGroup["direction"], relation: string, peer: string, from?: string) {
      const key = JSON.stringify(from === undefined ? [direction, relation] : [direction, relation, from]);
      const group = groups.get(key);
      if (group) {
        group.peers.add(peer);
        return;
      }
      // An inbound relation the page gives no words names the other kind's field, such as a
      // reviewed file's `ocrLanguage`: it reads as that kind words it, and says whose it is.
      const named = displayLabels?.[direction === "incoming" ? `^${relation}` : relation] !== undefined;
      const of = from ?? (direction === "incoming" && !named ? kindOf.get(peer) : undefined);
      const label = direction === "incoming" && !named && of
        ? relationLabel({ direction: "outgoing", relation }, (definitions?.[of] ?? data.kinds?.[of])?.display?.relations) || relationLabel({ direction, relation }, undefined)
        : relationLabel({ direction, relation }, displayLabels);
      if (label !== false) groups.set(key, { direction, relation, named, label: of ? label + " · " + kindTitle(data, of) : label, peers: new Set([peer]) });
    }
    // Two kinds can name this entity through relations of the same name, such as a Unit's and
    // another kind's `primaryLanguage`: each kind gets its own group, titled with the kind.
    const incoming = entry.detail?.relations?.in ?? [];
    const sources = new Map<string, Set<string>>();
    for (const edge of incoming) sources.set(edge.relation, (sources.get(edge.relation) ?? new Set()).add(kindOf.get(edge.from) ?? ""));
    for (const edge of incoming) add("incoming", edge.relation, edge.from, (sources.get(edge.relation)?.size ?? 0) > 1 ? kindOf.get(edge.from) ?? "" : undefined);
    for (const edge of entry.detail?.relations?.out ?? []) add("outgoing", edge.relation, edge.to);
    // The relations the page names come first: they are what it is about, such as a language's
    // units, ahead of a package's hundreds of reviewed files.
    const ordered = [...groups].sort(([, a], [, b]) => Number(b.named) - Number(a.named));
    return { ...entry, groups: ordered.map(([key, { direction, relation, label, peers }]): RelationGroup => {
      const single = direction === "outgoing" && peers.size === 1 && definition?.relations?.[relation]?.many !== true;
      const peer = [...peers];
      const names = relation === "ownedBy" ? [relation, "owner", "ownership.owner"] : [relation];
      const field = single ? names.find(name => {
        const value = fieldValue(entry.detail?.fields, name);
        return typeof value === "string" && (value === peer[0] || value === data.entitySources?.[peer[0]]?.original);
      }) : undefined;
      return { key, relation, direction, label, peers: peer, single, field };
    }) };
  });
}

const kindIndex = new WeakMap<CatalogReport, Map<string, string>>();

/** The kind of each catalog entity, built once per report. */
function peerKinds(data: CatalogReport): Map<string, string> {
  const known = kindIndex.get(data);
  if (known) return known;
  const index = new Map<string, string>();
  for (const [kind, ids] of Object.entries(data.catalog ?? {})) for (const id of ids ?? []) if (!index.has(id)) index.set(id, kind);
  kindIndex.set(data, index);
  return index;
}

export type RelationshipObservations = ReturnType<typeof relationshipObservations>;
