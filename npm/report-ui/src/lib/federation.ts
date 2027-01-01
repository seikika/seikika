import type { CatalogAlias, CatalogReport, EntityViewFacts, ReportAction, ReportChild, ReportData, ReportEntity, Score } from "../types";
import { withMetaCatalog } from "./meta-catalog";
import { examineStandards, standardOrigin } from "./shared-standards";

const map = <T>(): Record<string, T> => Object.create(null);
const entries = <T>(value?: Record<string, T>) => Object.entries(value ?? {});
const kindName = /^[A-Z][A-Za-z0-9]*$/;
const forbidden = new Set(["__proto__", "prototype", "constructor"]);
const record = (value: unknown): value is Record<string, unknown> =>
  Boolean(value && typeof value === "object" && !Array.isArray(value));
const strings = (value: unknown): value is string[] =>
  Array.isArray(value) && value.every(item => typeof item === "string");
const validMap = (value: unknown, check: (value: unknown, key: string) => boolean) =>
  record(value) && Object.entries(value).every(([key, value]) => !forbidden.has(key) && check(value, key));
const optionalMap = (value: unknown, check: (value: unknown, key: string) => boolean) =>
  value == null || validMap(value, check);
const textFields = (value: Record<string, unknown>, fields: string[]) =>
  fields.every(field => value[field] == null || typeof value[field] === "string");
const links = (value: unknown) =>
  value == null || Array.isArray(value) && value.every(link => record(link)
    && typeof link.url === "string" && textFields(link, ["title"]));
const number = (value: unknown) => value == null || typeof value === "number" && Number.isFinite(value);
const level = (value: unknown) => typeof value === "string" && /^[a-z][a-z0-9-]*$/.test(value) && !forbidden.has(value);
const score = (value: unknown) => record(value) && level(value.level)
  && optionalMap(value.rules, item => typeof item === "string")
  && optionalMap(value.evidence, () => true)
  && optionalMap(value.measures, number) && optionalMap(value.values, () => true);
const list = (value: unknown, check: (value: unknown) => boolean) => value == null || Array.isArray(value) && value.every(check);
const input = (value: unknown): boolean => record(value) && textFields(value, ["type", "title", "description", "x-seikika-widget", "x-seikika-placeholder"])
  && list(value.enum, item => ["string", "number", "boolean"].includes(typeof item))
  && ["enumNames", "x-seikika-entities"].every(key => value[key] == null || strings(value[key]))
  && (value.items == null || input(value.items)) && inputFields(value);
const inputFields = (value: Record<string, unknown>) => optionalMap(value.properties, input) && (value.required == null || strings(value.required));
/** `const`, `enum` or `not` around one of them. */
const comparison = (value: unknown): boolean => record(value) && (value.enum == null || Array.isArray(value.enum)) && (value.not == null || comparison(value.not));
const condition = (value: unknown): boolean => record(value) && optionalMap(value.properties, comparison)
  && (value.required == null || strings(value.required)) && list(value.allOf, condition) && list(value.anyOf, condition)
  && (value.not == null || condition(value.not));
const actionInputs = (value: unknown) => record(value) && inputFields(value)
  && list(value.allOf, rule => record(rule) && condition(rule.if)
    && [rule.then, rule.else].every(branch => branch == null || record(branch) && inputFields(branch)))
  && list(value["x-seikika-sections"], section => record(section) && textFields(section, ["title", "description"]) && strings(section.inputs));
const action = (value: unknown) => record(value) && textFields(value, ["description", "scope", "approval", "permission"])
  && typeof value.name === "string" && typeof value.kind === "string" && typeof value.executor === "string"
  && optionalMap(value.choices, targets => validMap(targets, strings))
  && strings(value.entities) && (value.inputs == null || actionInputs(value.inputs));
const viewNext = (value: unknown) => record(value) && typeof value.state === "string" && textFields(value, ["level"])
  && (value.rules == null || strings(value.rules));
/** A page spec's shape: sections, each with an id and one-key blocks. */
function pageSpec(value: unknown): boolean {
  return record(value) && Array.isArray(value.sections) && value.sections.every(section => record(section)
    && typeof section.id === "string" && textFields(section, ["question", "layout"])
    && (section.blocks == null || Array.isArray(section.blocks) && section.blocks.every(block => record(block)
      && Object.keys(block).length === 1 && Object.values(block).every(record))));
}

const viewOwner = (value: unknown) => record(value) && textFields(value, ["owner", "status", "source"]);
const viewFacts = (value: unknown) => record(value)
  && (value.owner == null || viewOwner(value.owner))
  && (value.location == null || record(value.location) && typeof value.location.url === "string"
    && /^https?:\/\//.test(value.location.url) && textFields(value.location, ["repository", "path", "from"]))
  && optionalMap(value.next, viewNext)
  && optionalMap(value.blocks, blockValue);
/** An evaluated block: exactly one of `params`, `hidden: true` or an `error`. */
const blockValue = (value: unknown) => record(value) && Object.keys(value).length === 1
  && (record(value.params) || value.hidden === true || typeof value.error === "string");
const edge = (value: unknown, endpoint: string) => record(value)
  && typeof value.relation === "string" && typeof value[endpoint] === "string";
function scorecardTarget(value: Record<string, unknown>): boolean {
  if (value.trait == null) {
    return typeof value.kind === "string" && kindName.test(value.kind) && value.targetKinds == null;
  }
  return value.kind == null && typeof value.trait === "string" && kindName.test(value.trait)
    && strings(value.targetKinds) && value.targetKinds.length > 0
    && value.targetKinds.every(kind => kindName.test(kind));
}

const origins = (value: unknown) => validMap(value, item => typeof item === "string");

function valid(data: unknown): data is ReportData {
  return record(data) && typeof data.portal === "string" && textFields(data, ["portalName"])
    && validMap(data.catalog, (value, kind) => kindName.test(kind) && strings(value))
    && validMap(data.scorecards, value => record(value)
      && textFields(value, ["title", "description", "rationale", "owner", "track", "appliesTo"])
      && scorecardTarget(value) && strings(value.levels) && value.levels.every(level)
      && links(value.links) && validMap(value.rules, rule => record(rule)
        && textFields(rule, ["level", "fix", "title", "rationale", "check", "basis", "unit"]) && links(rule.links)))
    && validMap(data.scores, rows => validMap(rows, score))
    && (data.ownerSets == null || Array.isArray(data.ownerSets) && data.ownerSets.every(viewOwner))
    && optionalMap(data.views, value => viewFacts(value) && record(value) && (value.ownerIndex === undefined
      || value.owner == null && Array.isArray(data.ownerSets) && Number.isInteger(value.ownerIndex)
        && (value.ownerIndex as number) >= 0 && (value.ownerIndex as number) < data.ownerSets.length))
    && (data.federated == null || record(data.federated)
      && (data.federated.pages == null || Array.isArray(data.federated.pages) && data.federated.pages.every(viewFacts))
      && optionalMap(data.federated.views, ids => validMap(ids, entry => record(entry) && Number.isInteger(entry.page)
        && (entry.results == null || record(entry.results)))))
    && optionalMap(data.pageTemplates, pageSpec)
    && (data.kindGroups == null || Array.isArray(data.kindGroups) && data.kindGroups.every(group => record(group)
      && typeof group.name === "string" && textFields(group, ["title", "description"]) && strings(group.kinds)))
    && (data.collections == null || Array.isArray(data.collections) && data.collections.every(c => record(c)
      && typeof c.name === "string" && typeof c.title === "string" && textFields(c, ["description"])
      && strings(c.kinds) && strings(c.columns) && strings(c.members) && optionalMap(c.cardFacts, strings)))
    && optionalMap(data.tracks, value => record(value) && textFields(value, ["title", "owner", "description"]) && links(value.links))
    && optionalMap(data.campaigns, value => record(value)
      && textFields(value, ["title", "track", "owner", "description", "start", "end", "status"])
      && ["targetPercent", "inScope", "meeting", "percent", "measure"].every(key => number(value[key]))
      && Array.isArray(value.includes) && value.includes.every(item => record(item) && typeof item.scorecard === "string"
        && textFields(item, ["atLeast"]) && (item.rules == null || strings(item.rules)))
      && (value.milestones == null || Array.isArray(value.milestones)
        && value.milestones.every(item => record(item) && typeof item.name === "string" && number(item.targetPercent)))
      && optionalMap(value.entities, item => record(item) && typeof item.meeting === "boolean" && (item.gaps == null || strings(item.gaps))))
    && optionalMap(data.kinds, (value, kind) => record(value) && kindName.test(kind) && textFields(value, ["title", "description"])
      && (value.page == null || pageSpec(value.page)))
    && optionalMap(data.entityOverview, value => record(value)
      && textFields(value, ["title", "displayName", "name", "description", "owner", "repositoryUrl", "sourceUrl"])
      // A catalog kind can use `links` as a metric, such as the Rule kind's link count.
      && (links(value.links) || number(value.links))
      && (value.ownership == null || record(value.ownership) && textFields(value.ownership, ["owner", "status"])))
    && (data.provenanceSets == null || Array.isArray(data.provenanceSets) && data.provenanceSets.every(origins))
    && optionalMap(data.entities, value => record(value) && record(value.fields)
      && (value.provenance == null || origins(value.provenance))
      && (value.provenanceIndex === undefined || value.provenance == null && Array.isArray(data.provenanceSets)
        && typeof value.provenanceIndex === "number" && Number.isInteger(value.provenanceIndex)
        && value.provenanceIndex >= 0 && value.provenanceIndex < data.provenanceSets.length)
      && (value.relations == null || record(value.relations) && Array.isArray(value.relations.out)
        && value.relations.out.every(item => edge(item, "to"))
        && (data.incomingFromOutgoing ? value.relations.in === undefined
          : Array.isArray(value.relations.in) && value.relations.in.every(item => edge(item, "from")))))
    && (data.incomingFromOutgoing === undefined || data.incomingFromOutgoing === true)
    && (data.assessmentKinds == null || strings(data.assessmentKinds))
    && (data.repoRollup == null || strings(data.repoRollup))
    && optionalMap(data.sharedStandards, value => record(value) && typeof value.title === "string"
      && typeof value.version === "string" && (value.role === "issuer" || value.role === "adopter")
      && typeof value.fingerprint === "string" && /^sha256:[a-f0-9]{64}$/.test(value.fingerprint) && strings(value.scorecards))
    && optionalMap(data.standardLinks, value => record(value) && textFields(value, ["authority"]) && strings(value.adopters))
    && optionalMap(data.rubrics, value => record(value) && typeof value.name === "string"
      && typeof value.kind === "string" && textFields(value, ["description", "subject"]) && links(value.links)
      && Array.isArray(value.criteria) && value.criteria.every(criterion => record(criterion)
        && typeof criterion.name === "string" && typeof criterion.question === "string"
        && textFields(criterion, ["guidance"])))
    && optionalMap(data.unassessed, strings)
    && optionalMap(data.comparisons, value => record(value) && typeof value.subject === "string" && strings(value.peers)
      && validMap(value.verdict, item => typeof item === "string")
      && validMap(value.rules, item => validMap(item, standing => typeof standing === "string"))
      && optionalMap(value.scores, score) && optionalMap(value.titles, item => item == null || typeof item === "string")
      && optionalMap(value.reads, strings) && optionalMap(value.facts, record)
      && optionalMap(value.fields, item => item == null || typeof item === "string"))
    && (data.actions == null || Array.isArray(data.actions) && data.actions.every(action))
    && (data.catalogAliases == null || Array.isArray(data.catalogAliases) && data.catalogAliases.every(rule =>
      record(rule) && strings(rule.source) && rule.source.length > 0 && rule.source.every(key => key.length > 0 && key.length <= 200)
      && typeof rule.kind === "string" && kindName.test(rule.kind) && typeof rule.from === "string" && typeof rule.to === "string"))
    && (data.children == null || Array.isArray(data.children));
}

function aliasesFor(rules: CatalogAlias[], parent: CatalogReport, child: CatalogReport) {
  const aliases = new Map<string, string>();
  const fromCounts = new Map<string, number>();
  const toCounts = new Map<string, number>();
  for (const { from, to } of rules) {
    fromCounts.set(from, (fromCounts.get(from) ?? 0) + 1);
    toCounts.set(to, (toCounts.get(to) ?? 0) + 1);
  }
  for (const { from, to, kind } of rules) {
    if (fromCounts.get(from) === 1 && toCounts.get(to) === 1
        && child.catalog[kind]?.includes(from) && parent.catalog[kind]?.includes(to)
        && !child.metaDetails[from] && !parent.metaDetails[to]) aliases.set(from, to);
  }
  return aliases;
}

/** The incoming edges that a compact publication leaves out, in the order the report has them. */
function incomingEdges(data: ReportData): Map<string, { relation: string; from: string }[]> {
  const incoming = new Map<string, { relation: string; from: string }[]>();
  for (const [from, { relations }] of entries(data.entities)) {
    for (const { relation, to } of relations?.out ?? []) {
      const edges = incoming.get(to) ?? [];
      edges.push({ from, relation });
      incoming.set(to, edges);
    }
  }
  const order = (a: string, b: string) => a < b ? -1 : a > b ? 1 : 0;
  for (const edges of incoming.values()) {
    edges.sort((a, b) => order(a.relation, b.relation) || order(a.from, b.from));
  }
  return incoming;
}

function rewriteRelations(detail: ReportEntity, id: (original: string) => string): ReportEntity {
  if (!detail.relations) return detail;
  return {
    ...detail,
    relations: {
      in: (detail.relations?.in ?? []).map(row => ({ ...row, from: id(row.from) })),
      out: (detail.relations?.out ?? []).map(row => ({ ...row, to: id(row.to) })),
    },
  };
}

/** The federation keys the top portal's composed view gives the entity a source reports as `original`. */
function composedPage(parent: CatalogReport, path: string[], original: string): EntityViewFacts | undefined {
  const entry = parent.federated?.views?.[path.join("/")]?.[original];
  const page = entry && parent.federated?.pages?.[entry.page];
  return page && (entry.results ? { ...page, results: entry.results } : page);
}

/** A source's own view facts with the keys the top portal's composed view gives the same entity:
 * what its kind's word means here, who else reports it, and whether they agree. The source keeps
 * its next steps, location and owner; the composed owner wins only where the term has a steward. */
function withComposed(facts: EntityViewFacts | undefined, composed: EntityViewFacts | undefined): EntityViewFacts | undefined {
  if (!composed) return facts;
  const { next: _next, location: _location, blocks: _blocks, owner, ...keys } = composed;
  return { ...facts, ...keys, owner: owner?.source === "steward" || !facts?.owner ? owner ?? facts?.owner : facts.owner };
}

function withTitle(value: { title?: string | null }, fallback: string, source: string) {
  return (value.title || fallback) + " · " + source;
}

function reportScore(row: Score): Score {
  if (!row.evidence) return row;
  const text = (value: unknown) => typeof value === "string" ? value : JSON.stringify(value);
  return { ...row, evidence: Object.fromEntries(entries(row.evidence).map(([rule, evidence]) => [
    rule, Array.isArray(evidence) ? evidence.map(text) : text(evidence),
  ])) };
}

/** Expand backward parent indices without recursive calls or modifying a published snapshot. */
function expandTree(report: ReportData): ReportData {
  if (!Array.isArray(report.sourceTree)) return report;
  const root = { ...report, children: [...(report.children ?? [])] };
  const nodes: (ReportData | undefined)[] = [root];
  for (const row of report.sourceTree) {
    const parent = record(row) && Number.isInteger(row.parent) ? nodes[row.parent] : undefined;
    if (!parent || !valid(row.report)) {
      if (parent) parent.children!.push({ ...row, report: undefined });
      nodes.push(undefined);
      continue;
    }
    const node = { ...row.report, children: [...(row.report.children ?? [])] };
    parent.children!.push({ ...row, report: node });
    nodes.push(node);
  }
  return root;
}

/** Flatten snapshots while keeping the parent policy and every child's data independently keyed. */
export function aggregateReport(snapshot: ReportData): CatalogReport {
  const parent = withMetaCatalog(expandTree(snapshot));
  if (!parent.children?.length && !parent.organization && !parent.sharedStandards) return parent;
  const out: CatalogReport = {
    ...parent, catalog: map(), scorecards: map(), scores: map(), campaigns: map(), tracks: map(),
    entityOverview: map(), entities: map(), views: map(), kinds: map(), unassessed: map(), comparisons: map(), rubrics: map(),
    sources: map(), entitySources: map(), entityObservations: map(), entityRedirects: map(), comparisonSources: map(),
    repoRollupsByCard: map(), itemSources: map(), sourceKinds: map(), publishedCards: map(),
    actions: [], kindGroups: [], collections: [], assessmentIds: [], metaDetails: map(),
  };
  const sources = out.sources!;
  const entitySources = out.entitySources!;
  const observations = out.entityObservations!;
  const actionRows = out.actions!;
  const parentKey = "local";
  const localAdopter = Object.values(parent.sharedStandards ?? {}).some(standard => standard.role === "adopter");
  sources[parentKey] = { title: parent.portal, local: true, standardRole: localAdopter ? "adopter" : undefined };
  const label = (key: string) => sourceLabel(out, key);
  const names = new Set([
    ...Object.values(parent.catalog).flat(), ...Object.keys(parent.scorecards), ...Object.keys(parent.tracks ?? {}),
    ...Object.keys(parent.campaigns ?? {}), ...Object.keys(parent.rubrics ?? {}),
  ]);
  const forwarded = new Map<string, ReportAction>();
  for (const action of parent.actions ?? []) {
    if (action.portal) forwarded.set(JSON.stringify([action.portal.key, action.name]), action);
  }
  const matched = new Set<ReportAction>();
  const grouped = new Set<string>();
  type AliasScope = { portal: CatalogReport; rules: CatalogAlias[]; resolve: (id: string) => string };
  const aliasRules = new Map<string, AliasScope[]>();
  type Node = { doc: CatalogReport; key: string; path: string[]; withheld?: Set<string> };
  function* add({ doc, key, path, withheld }: Node): Generator<Node> {
    out.sourceKinds![key] = doc.kinds ?? {};
    sources[key].snapshot = doc.snapshot;
    if (!path.length && typeof doc.publication?.asOf === "string") sources[key].receipt = { asOf:doc.publication.asOf };
    sources[key].portal = doc.portalName ?? doc.portal;
    const mapped = new Map<string, string>();
    function id(original: string) {
      if (!path.length) return original;
      let result = mapped.get(original);
      if (result) return result;
      result = "@" + path.map(encodeURIComponent).join("/") + "/" + original;
      while (names.has(result)) result = "@" + result;
      names.add(result);
      mapped.set(original, result);
      out.itemSources![result] = key;
      return result;
    }
    const aliases = new Map<string, string>();
    for (const scope of aliasRules.get(JSON.stringify(path)) ?? []) {
      for (const [from, to] of aliasesFor(scope.rules, scope.portal, doc)) {
        if (!aliases.has(from)) aliases.set(from, scope.resolve(to));
      }
    }
    const entityId = (original: string) => aliases.get(original) ?? id(original);
    const keepCampaign = (name: string) => !doc.campaigns?.[name]?.includes.some(item => withheld?.has(item.scorecard));
    const cardTitle = (name: string) => withTitle(doc.scorecards[name], name,
      (!path.length ? standardOrigin(doc, name) : undefined) ?? (sources[key].standardRole === "adopter"
        ? "Team standard · " + sources[key].title : label(key)));
    // Interpret each declaration in its author's source namespace. An outer explicit
    // alias takes precedence, and intermediate targets can themselves be aliased.
    const declarations = new Map<string, CatalogAlias[]>();
    for (const rule of doc.catalogAliases ?? []) {
      const destination = JSON.stringify([...path, ...rule.source]);
      const rules = declarations.get(destination) ?? [];
      rules.push(rule);
      declarations.set(destination, rules);
    }
    for (const [destination, rules] of declarations) {
      const scopes = aliasRules.get(destination) ?? [];
      scopes.push({ portal: doc, rules, resolve: entityId });
      aliasRules.set(destination, scopes);
    }
    const incoming = doc.incomingFromOutgoing ? incomingEdges(doc) : undefined;
    const owner = <T>(value: T) => typeof value === "string" && doc.entityOverview?.[value] ? entityId(value) : value;
    for (const [kind, metadata] of entries(doc.kinds)) out.kinds![kind] ??= metadata;
    for (const [kind, ids] of entries(doc.catalog)) {
      const values = out.catalog[kind] ??= [];
      for (const original of [...new Set(ids)]) {
        const meta = doc.metaDetails[original];
        if (meta && ((meta.kind === "Scorecard" || meta.kind === "Rule") && withheld?.has(meta.name)
          || meta.kind === "Campaign" && !keepCampaign(meta.name))) continue;
        const canonical = aliases.get(original);
        const stated = doc.entities?.[original];
        const raw = incoming && stated?.relations
          ? { ...stated, relations: { ...stated.relations, in: incoming.get(original) ?? [] } } : stated;
        const detail = raw?.provenanceIndex === undefined ? raw : {
          fields: raw.fields, relations: raw.relations, provenance: doc.provenanceSets?.[raw.provenanceIndex],
        };
        const fields = doc.entityOverview?.[original];
        const ownership = fields && record(fields.ownership) ? fields.ownership : undefined;
        const scorecardTitle = meta?.kind === "Scorecard" && (doc.sharedStandards || sources[key].standardRole) && cardTitle(meta.name);
        const overview: Record<string, unknown> | undefined = fields && { ...fields, owner: owner(fields.owner),
          ...(scorecardTitle ? { title: scorecardTitle } : {}),
          ...(ownership ? { ownership: { ...ownership, owner: owner(ownership.owner) } } : {}) };
        if (canonical) {
          out.entityRedirects![id(original)] = canonical;
          (observations[canonical] ??= []).push({ source: key, original, overview, detail: detail && rewriteRelations(detail, entityId) });
          continue;
        }
        const entity = id(original);
        if (meta) out.metaDetails[entity] = "name" in meta ? { ...meta, name: id(meta.name) } : meta;
        values.push(entity);
        if (meta?.kind === "Assessment") out.assessmentIds!.push(entity);
        const repository = !path.length && parent.organization
          ? overview?.repository ?? (kind === "Repository" ? overview?.name : undefined)
          : undefined;
        const source = typeof repository === "string" ? "repository:" + repository : key;
        if (source !== key) sources[source] ??= { title: String(repository), parent: key, repository: true };
        entitySources[entity] = { source, original };
        if (overview) out.entityOverview![entity] = overview;
        const { ownerIndex, ...view } = doc.views?.[original] ?? {};
        if (ownerIndex !== undefined) view.owner = doc.ownerSets?.[ownerIndex];
        const facts = withComposed(doc.views?.[original] && view, composedPage(parent, path, original));
        if (facts) out.views![entity] = { ...facts, owner: facts.owner && { ...facts.owner, owner: owner(facts.owner.owner) },
          next: facts.next && Object.fromEntries(entries(facts.next).map(([card, step]) => [id(card), step])),
          results: facts.results && Object.fromEntries(entries(facts.results)
            .filter(([card]) => doc.scorecards[card] && !withheld?.has(card)).map(([card, result]) => [id(card), result])) };
        if (detail) out.entities![entity] = rewriteRelations(detail, entityId);
      }
    }
    for (const view of doc.collections ?? []) {
      // A child's membership was evaluated by that publisher. Resolve aliases and source-qualified IDs
      // before showing it beside the parent's collections, including those with the same local name.
      const ids = [...new Set(view.members.map(entityId))];
      const overrides = Object.fromEntries(entries(view.cardFacts ?? {}).map(([original, fields]) => [entityId(original), fields]));
      out.collections!.push({ ...view, name: id(view.name), title: path.length ? withTitle(view, view.name, label(key)) : view.title, members: ids, cardFacts: overrides });
    }
    for (const group of doc.kindGroups ?? []) {
      const kinds = group.kinds.filter(kind => !grouped.has(kind) && out.catalog[kind]?.length);
      if (!kinds.length) continue;
      kinds.forEach(kind => grouped.add(kind));
      out.kindGroups!.push({ ...group, name: id(group.name), kinds });
    }
    for (const [name, card] of entries(doc.scorecards)) if (!withheld?.has(name)) {
      out.publishedCards![id(name)] = { name, definition: card };
      out.scorecards[id(name)] = {
        ...card, title: cardTitle(name), owner: owner(card.owner),
        standard: Object.values(doc.sharedStandards ?? {}).find(standard => standard.scorecards.includes(name)),
        track: card.track ? id(card.track) : card.track,
      };
    }
    const rollup = doc.repoRollup?.filter(card => !withheld?.has(card)).map(id) ?? [];
    for (const name of rollup) out.repoRollupsByCard![name] = rollup;
    for (const [name, rubric] of entries(doc.rubrics)) {
      const entity = id(name);
      out.rubrics![entity] = rubric;
      entitySources[entity] ??= { source: key, original: name };
    }
    for (const [name, rows] of entries(doc.scores)) if (!withheld?.has(name)) out.scores[id(name)] =
      Object.fromEntries(entries(rows).map(([target, row]) => [entityId(target), path.length ? reportScore(row) : row]));
    for (const [name, track] of entries(doc.tracks)) out.tracks![id(name)] = {
      ...track, title: withTitle(track, name, label(key)), owner: owner(track.owner),
    };
    for (const [name, campaign] of entries(doc.campaigns)) if (keepCampaign(name)) out.campaigns![id(name)] = {
      ...campaign, title: withTitle(campaign, name, label(key)), owner: owner(campaign.owner),
      track: campaign.track ? id(campaign.track) : campaign.track,
      includes: campaign.includes.map(include => ({ ...include, scorecard: id(include.scorecard) })),
      entities: campaign.entities && Object.fromEntries(entries(campaign.entities).map(([target, row]) => [entityId(target), {
        ...row, gaps: row.gaps?.map(gap => gap.replace(/^([^:]+)(:.*)$/, (_, card, rest) => id(card) + rest)),
      }])),
    };
    for (const [name, values] of entries(doc.unassessed)) if (!withheld?.has(name)) out.unassessed![id(name)] = values.map(entityId);
    for (const [name, comparison] of entries(doc.comparisons)) {
      if (withheld?.has(name)) continue;
      out.comparisonSources![id(name)] = key;
      out.comparisons![id(name)] = {
        ...comparison, subject: entityId(comparison.subject), peers: comparison.peers.map(entityId),
        verdict: Object.fromEntries(entries(comparison.verdict).map(([target, verdict]) => [entityId(target), verdict])),
        rules: Object.fromEntries(entries(comparison.rules).map(([rule, scores]) =>
          [rule, Object.fromEntries(entries(scores).map(([target, value]) => [entityId(target), value]))])),
        titles: Object.fromEntries(entries(comparison.titles).map(([target, value]) => [entityId(target), value])),
        facts: Object.fromEntries(entries(comparison.facts).map(([target, value]) => [entityId(target), value])),
        scores: Object.fromEntries(entries(comparison.scores).map(([target, value]) => [entityId(target), path.length ? reportScore(value) : value])),
      };
    }
    for (const item of doc.actions ?? []) {
      if (!path.length && item.portal) continue;
      const link = path.length === 1 && !item.portal ? forwarded.get(JSON.stringify([path[0], item.name])) : undefined;
      if (link) matched.add(link);
      actionRows.push({
        ...item, ...(link ? { inputs: link.inputs, approval: link.approval, permission: link.permission } : {}),
        catalogId: item.catalogId && id(item.catalogId),
        source: key, entities: item.entities.map(entityId), target: link?.entities[0],
        choices: item.choices && Object.fromEntries(entries(item.choices).map(([input, targets]) =>
          [input, Object.fromEntries(entries(targets).map(([target, values]) => [entityId(target), values]))])),
        previewOnly: path.length > 0 && (!link || item.entities.length > 1),
      });
    }
    for (const item of doc.children ?? []) {
      if (!record(item) || typeof item.key !== "string" || !item.key || item.key.length > 200) continue;
      const child = item as unknown as ReportChild;
      const next = [...path, child.key];
      const sourceKey = "child:" + JSON.stringify(next);
      if (sources[sourceKey]) continue;
      const title = typeof child.title === "string" ? child.title : child.key;
      // Preserve a failed refresh separately from an unreadable publication.
      // Forward only public fields, never an arbitrary transport object.
      const info = child.source;
      const text = (v: unknown) => typeof v === "string" && v.length ? v : undefined;
      sources[sourceKey] = {
        receipt: {
          status:text(info?.status), error:text(info?.error), asOf:text(info?.asOf) ?? text(child.report?.publication?.asOf),
          acceptedAt:text(info?.acceptedAt), maxStaleness:text(info?.maxStaleness),
          transport:text(info?.transport), commit:text(info?.commit),
        },
        title: path.length ? sources[key].title + " / " + title : title, name: title, parent: key,
        commit: typeof child.commit === "string" ? child.commit : undefined,
        digest: typeof child.digest === "string" ? child.digest : undefined,
        error: typeof child.error === "string" ? child.error : undefined,
      };
      const published = valid(child.report) ? withMetaCatalog(expandTree(child.report)) : undefined;
      if (!published) sources[sourceKey].error ??= "The published report could not be loaded.";
      const links = !path.length && examineStandards(parent, out, child, sourceKey, published,
        published ? aliasesFor(declarations.get(JSON.stringify(next)) ?? [], doc, published) : new Map());
      if (published && !(links && links.authoritySource)) {
        yield { doc: published, key: sourceKey, path: next, withheld: links ? links.withheld : undefined };
      }
    }
  }
  // Resume each parent after its child, preserving the established depth-first order.
  const pending = [add({ doc: parent, key: parentKey, path: [] })];
  while (pending.length) {
    const child = pending[pending.length - 1].next();
    if (child.done) pending.pop();
    else pending.push(add(child.value));
  }
  for (const action of parent.actions ?? []) {
    if (!action.portal) continue;
    if (matched.has(action)) {
      const id = action.catalogId!;
      delete out.metaDetails[id];
      if (!snapshot.catalog.Action?.includes(id)) {
        out.catalog.Action = out.catalog.Action.filter(item => item !== id);
        delete out.entityOverview![id];
        delete entitySources[id];
      }
      continue;
    }
    const key = "child:" + JSON.stringify([action.portal.key]);
    actionRows.push({ ...action, source: sources[key] ? key : undefined });
  }
  return out;
}

export function sourceLabel(data: ReportData, key: string | undefined): string {
  if (!key) return "";
  const source = data.sources?.[key];
  if (!source) return "";
  const label = source.local ? (source.standardRole === "adopter" ? "Team portal" : data.organization ? "Federation standard" : "Local")
    : source.repository ? "Source repository" : source.standardRole === "issuer" ? "Federal comparison"
      : source.standardRole === "adopter" ? "Team portal" : "Child portal";
  return label + " · " + source.title;
}

export function entitySource(data: ReportData, id: string): string {
  return sourceLabel(data, data.entitySources?.[id]?.source);
}

export function entitySourceKeys(data: ReportData, id: string): string[] {
  const primary = data.entitySources?.[id]?.source;
  return [...new Set([...(primary ? [primary] : []), ...(data.entityObservations?.[id] ?? []).map(item => item.source)])];
}
