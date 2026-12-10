// Shared by the federation catalog pages and the playground: result types, layout helpers, the
// engine loader and a small markdown renderer for scenario stories.

export interface Team { id: string; title: string; type: string; parent?: string; interactions?: { with: string; mode: string }[] }
export interface Finding { severity: 'error' | 'warning' | 'info'; code: string; term: string; sources: string[]; message: string }
export interface NamespaceUse { owner?: string; fields: Record<string, string> }
export interface TermUse { source: string; kind: string; owner?: string; fields: Record<string, string>; namespaces: Record<string, NamespaceUse> }
export interface Term { meaning: string; steward?: string | null; uses: TermUse[]; sources: string[] }
export interface ScoreRow {
  source: string; scorecard: string; owner: string; kind: string; term: string; trait?: string; terms?: string[]; merged: boolean;
  levels: string[]; results: Record<string, string>; byLevel: Record<string, number>; scored: number; passing: number;
}
export interface View {
  portal: string; sources: string[]; invalidSources: string[]; terms: Record<string, Term>; findings: Finding[];
  catalog: Record<string, Record<string, { sources: string[]; kinds: Record<string, string>; fields: Record<string, unknown>; provenance: Record<string, string> }>>;
  conflicts: { field: string; kept?: string; dropped: string; entity: string }[]; scores: ScoreRow[];
}
export interface Portal {
  key: string; title: string; owner: string; team: string; parent?: string | null; children: string[];
  includes: { key: string; name: string; version: string; owner: string }[]; valid: boolean;
  diagnostics: { code: string; path: string; message: string }[]; records: number;
  kinds?: { name: string; owner?: string | null; fields: Record<string, { type: string; namespace?: string; owner?: string; computed?: boolean }>; extensible: boolean }[];
  scorecards?: { name: string; kind: string; owner: string; levels: string[]; title?: string | null; package?: string | null }[];
  entities?: Record<string, { kind: string; fields: Record<string, unknown> }>;
  scores?: Record<string, Record<string, string>>;
}
export interface Result {
  ok: boolean; name: string; title: string; pattern: string; summary: string; story: string; highlights: string[];
  capabilities: string[]; references: { title: string; url?: string }[]; recognize: string; grouping: string[];
  squads?: { template: string; token: string; stack: string[]; count: number } | null;
  teams: Record<string, Team>; teamOrder: string[];
  packages: Record<string, { name: string; owner: string; team: string; version: string; description: string; kinds: string[]; extensions: { kind: string; namespace: string }[]; scorecards: string[] }>;
  order: string[]; portals: Record<string, Portal>; views: Record<string, View>;
  assertions: { name: string; expect: string; passed: boolean; error?: string }[];
  scenarioErrors?: string[];
  /** Problems with the scenario itself: errors stop evaluation, warnings don't. */
  issues?: { severity: 'error' | 'warning'; code: string; message: string }[];
}
export interface Scenario { name: string; file: string; yaml: string; result: Result }

/** Human labels for the capability tags scenarios carry. */
export const CAPABILITIES: Record<string, string> = {
  'kind-extensions': 'Kind extensions',
  'horizontal-portals': 'Horizontal portals',
  'shared-terms': 'Shared terms',
  'distinct-terms': 'Distinct terms',
  'term-aliases': 'Term aliases',
  'inherited-terms': 'Inherited terms',
  'inherited-decisions': 'Decisions travel up',
  'strict-terms': 'Strict vocabulary',
  'near-names': 'Near-miss names',
  collisions: 'Collision warnings',
  'closed-kinds': 'Closed kinds',
  'namespace-clash': 'Namespace clashes',
  'version-skew': 'Version skew',
  'breaking-changes': 'Breaking changes',
  'plan-before-merge': 'Preview before merge',
  'duplicate-detection': 'Duplicate detection',
  'diamond-includes': 'Diamond includes',
  'deep-trees': 'Deep trees',
  'nested-components': 'Monorepo components',
  graduation: 'Graduation',
  grassroots: 'Grassroots guilds',
  pilots: 'Pilots',
  rollup: 'Roll-ups',
  comparison: 'Comparisons',
  versions: 'Package versions',
  independence: 'Independent assurance',
};

/** How an organization groups its people: the gallery's finder, in a leader's words. */
export const GROUPINGS: Record<string, string> = {
  platform: 'Platform teams serving product teams',
  product: 'Product lines or divisions',
  function: 'Departments by craft',
  matrix: 'Matrix: craft × product',
  community: 'Guilds, chapters and communities',
  hierarchy: 'Deep management hierarchy',
  'self-managed': 'Self-managing circles',
  assurance: 'Regulated, with risk and audit',
  portfolio: 'Portfolio of companies or brands',
  acquisition: 'Acquisitions and mergers',
  region: 'Regions and local law',
  'open-source': 'Open source foundation',
  'code-structure': 'Monorepos and code ownership',
  rollout: 'Rolling out standards over time',
};

/** Team types, in legend order. Colours come from `.fed-type[data-type]` in federation.css. */
export const TEAM_TYPES: Record<string, string> = {
  leadership: 'Leadership',
  platform: 'Platform',
  'stream-aligned': 'Stream-aligned or product',
  enabling: 'Enabling',
  'complicated-subsystem': 'Complicated subsystem',
  division: 'Division or brand',
  function: 'Function or department',
  community: 'Guild, chapter or circle',
  acquired: 'Acquired',
};

export const MEANINGS: Record<string, { label: string; help: string }> = {
  shared: { label: 'Shared', help: 'Declared one concept; merged in this view.' },
  inherited: { label: 'Inherited', help: 'One owner defines it everywhere; merged without a declaration.' },
  unique: { label: 'Unique', help: 'Only one portal uses the word.' },
  distinct: { label: 'Distinct', help: 'Declared homonyms; kept apart and labelled by source.' },
  collision: { label: 'Collision', help: 'Two owners use the word and nobody has decided; kept apart and flagged.' },
};

/** A stable colour slot (0–7) per team, in the order the scenario lists teams. */
export function palette(result: Pick<Result, 'teamOrder'>): (team?: string | null) => number {
  const index = new Map(result.teamOrder.map((t, i) => [t, i % 8]));
  return (team) => {
    const id = team?.startsWith('group:') ? team.slice(6) : team;
    return id ? index.get(id) ?? 7 : 7;
  };
}

export function teamTitle(result: Pick<Result, 'teams'>, owner?: string | null): string {
  const id = owner?.startsWith('group:') ? owner.slice(6) : owner;
  return (id && result.teams[id]?.title) || owner || 'unowned';
}

export interface Placed { id: string; x: number; y: number; depth: number }

/** A tidy tree layout: leaves take slots left to right, a parent sits over its children. */
export function layoutTeams(teams: Team[]): { nodes: Placed[]; width: number; height: number } {
  const ids = new Set(teams.map((t) => t.id));
  const children = new Map<string, string[]>();
  const roots: string[] = [];
  for (const t of teams) {
    if (t.parent && ids.has(t.parent)) children.set(t.parent, [...(children.get(t.parent) ?? []), t.id]);
    else roots.push(t.id);
  }
  const nodes: Placed[] = [];
  let slot = 0;
  let maxDepth = 0;
  const visit = (id: string, depth: number, seen: Set<string>): number => {
    if (seen.has(id)) return slot;
    seen.add(id);
    maxDepth = Math.max(maxDepth, depth);
    const kids = children.get(id) ?? [];
    let x: number;
    if (kids.length === 0) x = slot++;
    else {
      const xs = kids.map((k) => visit(k, depth + 1, seen));
      x = (xs[0] + xs[xs.length - 1]) / 2;
    }
    nodes.push({ id, x, y: depth, depth });
    return x;
  };
  const seen = new Set<string>();
  for (const r of roots) visit(r, 0, seen);
  return { nodes, width: Math.max(slot, 1), height: maxDepth + 1 };
}

const escape = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

function inline(s: string): string {
  return escape(s)
    .replace(/`([^`]+)`/g, '<code>$1</code>')
    .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
    .replace(/(^|[^*])\*([^*\s][^*]*)\*/g, '$1<em>$2</em>')
    .replace(/\[([^\]]+)\]\((https?:\/\/[^)\s]+|\/[^)\s]*)\)/g, '<a href="$2">$1</a>');
}

/** Paragraphs, bullet lists, pipe tables and inline code, bold, emphasis and links. Escapes HTML. */
export function markdown(text: string): string {
  const out: string[] = [];
  const blocks = text.trim().split(/\n\s*\n/);
  for (const block of blocks) {
    const lines = block.split('\n');
    if (lines.every((l) => /^\s*[-*] /.test(l) || /^\s{2,}\S/.test(l))) {
      const items: string[] = [];
      for (const l of lines) {
        if (/^\s*[-*] /.test(l)) items.push(l.replace(/^\s*[-*] /, ''));
        else items[items.length - 1] += ` ${l.trim()}`;
      }
      out.push(`<ul>${items.map((i) => `<li>${inline(i)}</li>`).join('')}</ul>`);
    } else if (lines.every((l) => l.trim().startsWith('|'))) {
      const rows = lines.filter((l) => !/^\s*\|[\s|:-]+\|\s*$/.test(l))
        .map((l) => l.trim().replace(/^\||\|$/g, '').split('|').map((c) => c.trim()));
      const [head, ...body] = rows;
      out.push(`<table><thead><tr>${head.map((c) => `<th>${inline(c)}</th>`).join('')}</tr></thead><tbody>${body
        .map((r) => `<tr>${r.map((c) => `<td>${inline(c)}</td>`).join('')}</tr>`).join('')}</tbody></table>`);
    } else {
      out.push(`<p>${inline(lines.join(' '))}</p>`);
    }
  }
  return out.join('\n');
}

/** Load the engine once; each evaluation gets a fresh instance (a panic aborts only that one). */
export function engine(url: string): (yaml: string) => Promise<Result> {
  let compiled: Promise<WebAssembly.Module> | undefined;
  return async (yaml) => {
    compiled ??= fetch(url).then(async (r) => {
      if (!r.ok) throw new Error(`engine: ${r.status} ${r.statusText}`);
      // Streaming compilation needs the application/wasm content type; fall back without it.
      try { return await WebAssembly.compileStreaming(r.clone()); } catch { return WebAssembly.compile(await r.arrayBuffer()); }
    });
    const module = await compiled;
    let memory: WebAssembly.Memory | undefined;
    const env = { seikika_random: (ptr: number, len: number) => crypto.getRandomValues(new Uint8Array(memory!.buffer, ptr, len)) };
    const instance = await WebAssembly.instantiate(module, { env });
    const exports = instance.exports as unknown as {
      memory: WebAssembly.Memory; seikika_alloc(n: number): number; seikika_free(p: number, n: number): void;
      seikika_evaluate(p: number, n: number): bigint;
    };
    memory = exports.memory;
    const input = new TextEncoder().encode(yaml);
    const ptr = exports.seikika_alloc(input.length);
    new Uint8Array(memory.buffer, ptr, input.length).set(input);
    const packed = exports.seikika_evaluate(ptr, input.length);
    const out = Number(packed >> 32n);
    const len = Number(packed & 0xffffffffn);
    const text = new TextDecoder().decode(new Uint8Array(memory.buffer, out, len));
    exports.seikika_free(out, len);
    return JSON.parse(text) as Result;
  };
}

/** The evolution simulator's engine: the same module as `engine`, through `seikika_simulate`. */
export function simulator(url: string): (request: object) => Promise<any> {
  let compiled: Promise<WebAssembly.Module> | undefined;
  return async (request) => {
    compiled ??= fetch(url).then(async (r) => {
      if (!r.ok) throw new Error(`engine: ${r.status} ${r.statusText}`);
      try { return await WebAssembly.compileStreaming(r.clone()); } catch { return WebAssembly.compile(await r.arrayBuffer()); }
    });
    const module = await compiled;
    let memory: WebAssembly.Memory | undefined;
    const env = { seikika_random: (ptr: number, len: number) => crypto.getRandomValues(new Uint8Array(memory!.buffer, ptr, len)) };
    const instance = await WebAssembly.instantiate(module, { env });
    const exports = instance.exports as unknown as {
      memory: WebAssembly.Memory; seikika_alloc(n: number): number; seikika_free(p: number, n: number): void;
      seikika_simulate(p: number, n: number): bigint;
    };
    memory = exports.memory;
    const input = new TextEncoder().encode(JSON.stringify(request));
    const ptr = exports.seikika_alloc(input.length);
    new Uint8Array(memory.buffer, ptr, input.length).set(input);
    const packed = exports.seikika_simulate(ptr, input.length);
    const out = Number(packed >> 32n);
    const len = Number(packed & 0xffffffffn);
    const text = new TextDecoder().decode(new Uint8Array(memory.buffer, out, len));
    exports.seikika_free(out, len);
    const answer = JSON.parse(text);
    if (answer.error) throw new Error(answer.error);
    return answer;
  };
}

/** Compress text into a URL-safe string for share links (deflate-raw, base64url). */
export async function pack(text: string): Promise<string> {
  const stream = new Blob([text]).stream().pipeThrough(new CompressionStream('deflate-raw'));
  const bytes = new Uint8Array(await new Response(stream).arrayBuffer());
  let bin = '';
  for (const b of bytes) bin += String.fromCharCode(b);
  return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

export async function unpack(packed: string): Promise<string> {
  const bin = atob(packed.replace(/-/g, '+').replace(/_/g, '/'));
  const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
  return new Response(stream).text();
}

/** The `squads.count` a scenario's YAML asks for: 1 when unset, null without a `squads` block. */
export function squadCount(yaml: string): number | null {
  const block = yaml.match(/^squads:\n((?:[ \t]+.*(?:\n|$))*)/m);
  if (!block) return null;
  const count = block[1].match(/^[ \t]+count:\s*(\d+)/m);
  return count ? Number(count[1]) : 1;
}

/** The YAML with `squads.count` set to `n`. Unchanged without a `squads` block. */
export function withSquads(yaml: string, n: number): string {
  const block = yaml.match(/^squads:\n((?:[ \t]+.*(?:\n|$))*)/m);
  if (!block) return yaml;
  const body = /^[ \t]+count:.*$/m.test(block[1])
    ? block[1].replace(/^([ \t]+)count:.*$/m, `$1count: ${n}`)
    : `${block[1].replace(/\n?$/, '\n')}  count: ${n}\n`;
  return yaml.replace(block[0], `squads:\n${body}`);
}
