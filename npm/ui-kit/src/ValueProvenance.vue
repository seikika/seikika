<script lang="ts">
/** One part of a trace the reader can inspect. Keep labels short and evidence in detail. */
export interface ProvenanceNode {
  label: string;
  value?: string;
  /** Evidence or definition text visible directly on the node. */
  summary?: string;
  detail?: string;
  /** Full references visible when the node is selected. */
  items?: string[];
  href?: string;
  linkLabel?: string;
}

/** Evidence, the operation that used it, and the definition that applies to the displayed result. */
export interface ProvenanceTrace {
  sources: ProvenanceNode[];
  /** Other reports available for comparison. They do not feed the displayed result. */
  comparisons?: ProvenanceNode[];
  operation?: ProvenanceNode;
  definition?: ProvenanceNode;
  result: ProvenanceNode;
  /** Place evidence next to the definition and give the trace an explicit trigger label. */
  presentation?: "judgment";
}
</script>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from "vue";
import { safeWebHref } from "./entity";

/** Opens the provenance graph for a displayed value. */
interface Props {
  /** Field or metric name used in the icon's accessible name and the dialog heading. */
  label: string;
  /** The recorded value sources, definition, and result the graph displays. */
  trace: ProvenanceTrace;
}
const props = defineProps<Props>();
const id = useId();
const panel = ref<HTMLDialogElement>();
const graph = ref<HTMLElement>();
const close = ref<HTMLButtonElement>();
const opened = ref(false);
const selected = ref("");
const paths = ref<{ line: string; arrow: string; definition?: boolean }[]>([]);
const size = ref("0 0 1 1");
let observer: ResizeObserver | undefined;

const judgment = computed(() => props.trace.presentation === "judgment");
const sources = computed(() => props.trace.sources.map((node, i) => ({ ...node, id: `source-${i}` })));
const grouped = computed(() => sources.value.length > (judgment.value ? 1 : 3));
const comparisons = computed(() => (props.trace.comparisons ?? []).map((node, i) => ({ ...node, id: `comparison-${i}` })));
const steps = computed(() => {
  const operation = props.trace.operation ? [{ ...props.trace.operation, id: "operation", type: judgment.value ? "Evaluation" : "Value path" }] : [];
  const definition = props.trace.definition ? [{ ...props.trace.definition, id: "definition", type: "Definition source" }] : [];
  return judgment.value ? [...definition, ...operation] : [...operation, ...definition];
});
const result = computed(() => ({ ...props.trace.result, id: "result" }));
const current = computed(() => [...sources.value, ...steps.value, ...comparisons.value, result.value].find(node => node.id === selected.value) ?? result.value);
const link = computed(() => {
  const href = current.value.href;
  return href && /^(?:#|\/(?!\/))[^\s\\]*$/.test(href) ? href : safeWebHref(href);
});

/** Measure the HTML nodes so the connection ends remain attached as labels wrap or the sheet resizes. */
function draw() {
  const canvas = graph.value;
  if (!canvas || !opened.value) return;
  const frame = canvas.getBoundingClientRect();
  if (!frame.width || !frame.height) return;
  size.value = `0 0 ${frame.width} ${frame.height}`;
  const box = (key: string) => canvas.querySelector<HTMLElement>(`[data-node="${key}"]`)?.getBoundingClientRect();
  const leaf = props.trace.operation ? "operation" : "result";
  const origins = grouped.value ? ["sources"] : sources.value.map(node => node.id);
  const connections: { from: string; to: string; definition?: boolean }[] = origins.map(from => ({ from, to: leaf }));
  if (props.trace.operation) connections.push({ from: "operation", to: "result" });
  if (props.trace.definition) connections.push({ from: "definition", to: leaf, definition: true });
  paths.value = connections.flatMap(({ from, to, definition }) => {
    const a = box(from);
    const b = box(to);
    if (!a || !b) return [];
    if (definition && to === "operation" && !judgment.value) {
      const direction = a.left > b.left ? 1 : -1;
      const x1 = (direction === 1 ? a.left : a.right) - frame.left;
      const y1 = a.top + a.height / 2 - frame.top;
      const x2 = (direction === 1 ? b.right : b.left) - frame.left + direction;
      const y2 = b.top + b.height / 2 - frame.top;
      const middle = (x1 + x2) / 2;
      return [{ line: `M${x1} ${y1}H${middle}V${y2}H${x2}`, arrow: `M${x2 + direction * 5} ${y2 - 3}L${x2} ${y2}l${direction * 5} 3`, definition }];
    }
    const x1 = a.left + a.width / 2 - frame.left;
    const y1 = a.bottom - frame.top;
    const x2 = b.left + b.width / 2 - frame.left;
    const y2 = b.top - frame.top - 1;
    const middle = (y1 + y2) / 2;
    return [{ line: `M${x1} ${y1}V${middle}H${x2}V${y2}`, arrow: `M${x2 - 3} ${y2 - 5}L${x2} ${y2}l3 -5`, definition }];
  });
}

async function show(event: MouseEvent) {
  if (!panel.value || opened.value) return;
  (event.currentTarget as HTMLButtonElement).focus({ preventScroll: true });
  selected.value = props.trace.operation ? "operation" : sources.value[0]?.id ?? steps.value[0]?.id ?? "result";
  opened.value = true;
  await nextTick();
  if (!opened.value || !panel.value || !graph.value) return;
  panel.value.showModal();
  close.value?.focus();
  draw();
  observer = new ResizeObserver(draw);
  observer.observe(graph.value);
}

function closed() {
  opened.value = false;
  observer?.disconnect();
  observer = undefined;
}

watch(() => props.trace, async () => {
  if (!opened.value) return;
  await nextTick();
  draw();
});
onBeforeUnmount(closed);
</script>

<template>
  <button type="button" class="provenance-trigger" :class="{ 'labeled-trigger': judgment }"
      :aria-label="(judgment ? 'Trace provenance for ' : 'View provenance for ') + label"
      title="View provenance" aria-haspopup="dialog" :aria-controls="id" :aria-expanded="opened" @click="show">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65"
        stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
        <rect x="9" y="2" width="6" height="6" rx="1" />
        <path d="M12 8v5m-7 3v-3h14v3" />
        <rect x="2" y="16" width="6" height="6" rx="1" />
        <rect x="16" y="16" width="6" height="6" rx="1" />
      </svg>
      <template v-if="judgment">Trace</template>
  </button>
  <dialog :id="id" ref="panel" class="provenance-dialog" :aria-labelledby="id + '-title'" @close="!panel?.open && closed()"
    @click.self="panel?.close()">
    <div v-if="opened" class="provenance-content" :data-judgment="judgment">
      <header>
        <div><span class="provenance-category">Provenance</span><h2 :id="id + '-title'">{{ label }}</h2></div>
        <button ref="close" class="provenance-close" type="button" @click="panel?.close()">Close</button>
      </header>
      <div ref="graph" class="provenance-graph" :data-operation="Boolean(trace.operation)" :data-judgment="judgment">
        <svg class="provenance-connections" :viewBox="size" aria-hidden="true" focusable="false">
          <g v-for="(path, i) in paths" :key="i" :class="{ 'provenance-definition-edge': path.definition }">
            <path :d="path.line" /><path :d="path.arrow" />
          </g>
        </svg>
        <div class="provenance-layers" :data-direct="!trace.operation && !!trace.definition && !!sources.length">
          <div v-if="sources.length" class="provenance-sources" data-node="sources" :data-grouped="grouped"
            :style="{ '--source-columns': Math.min(sources.length, 3) }" role="group" :aria-label="judgment ? 'Recorded evidence' : 'Value sources'">
            <button v-for="node in sources" :key="node.id" type="button" class="provenance-node"
              :data-node="node.id" :aria-pressed="selected === node.id" @click="selected = node.id">
              <span class="provenance-category">{{ judgment ? 'Evidence' : 'Value source' }}</span><strong>{{ node.label }}</strong>
              <span v-if="node.value">{{ node.value }}</span>
              <span v-if="node.summary" class="provenance-node-summary">{{ node.summary }}</span>
              <span v-if="node.items?.length" class="provenance-node-action">
                {{ selected === node.id ? 'Showing' : 'View' }} {{ node.items.length }} {{ node.items.length === 1 ? 'reference' : 'references' }}
              </span>
            </button>
          </div>
          <div v-if="steps.length" class="provenance-steps">
            <button v-for="node in steps" :key="node.id" type="button" class="provenance-node"
              :data-node="node.id" :aria-pressed="selected === node.id" @click="selected = node.id">
              <span class="provenance-category">{{ node.type }}</span><strong>{{ node.label }}</strong>
              <span v-if="node.value">{{ node.value }}</span>
              <span v-if="node.summary" class="provenance-node-summary">{{ node.summary }}</span>
            </button>
          </div>
        </div>
        <button type="button" class="provenance-node provenance-result" data-node="result"
          :aria-pressed="selected === 'result'" @click="selected = 'result'">
          <span class="provenance-category">{{ judgment ? 'Displayed result' : 'Displayed value' }}</span><strong>{{ result.value ?? result.label }}</strong>
          <span v-if="result.summary" class="provenance-node-summary">{{ result.summary }}</span>
        </button>
      </div>
      <div v-if="comparisons.length" class="provenance-comparisons" role="group" aria-label="Other reports">
        <span class="provenance-category">Other reports</span>
        <button v-for="node in comparisons" :key="node.id" type="button" class="provenance-node"
          :aria-pressed="selected === node.id" @click="selected = node.id">
          <strong>{{ node.label }}</strong><span v-if="node.value">{{ node.value }}</span>
        </button>
      </div>
      <div aria-live="polite">
        <div v-if="!judgment || current.detail || link || current.items?.length" class="provenance-detail">
          <span><strong>{{ current.label }}</strong> <span v-if="current.detail">{{ current.detail }}</span></span>
          <a v-if="link" :href="link" @click="panel?.close()">{{ current.linkLabel ?? "View source" }}</a>
          <ul v-if="current.items?.length" class="provenance-references">
            <li v-for="(item, index) in current.items" :key="index">{{ item }}</li>
          </ul>
        </div>
      </div>
      <div v-if="trace.definition" class="provenance-key">
        <span>{{ judgment ? 'Evidence path' : 'Value path' }}</span><span>Definition path</span>
      </div>
    </div>
  </dialog>
</template>

<style scoped>
.provenance-trigger, .provenance-close {
  display:inline-grid; place-items:center; flex:none; padding:2px 5px;
  min-width:28px; min-height:28px; border:1px solid transparent; border-radius:var(--radius-sm);
  background:transparent; color:var(--color-muted); font:inherit; cursor:pointer;
}
.provenance-trigger:hover, .provenance-close:hover, .provenance-trigger[aria-expanded="true"] {
  border-color:var(--color-line); background:var(--color-tint); color:var(--color-fg);
}
.labeled-trigger { display:inline-flex; align-items:center; gap:4px; white-space:nowrap; }
.provenance-dialog {
  width:min(42rem, calc(100% - 2rem)); max-height:calc(100dvh - 2rem); padding:0;
  border:1px solid var(--color-line); border-radius:var(--radius-section);
  background:var(--color-card); color:var(--color-fg); box-shadow:var(--shadow-3);
}
.provenance-dialog::backdrop { background:color-mix(in srgb, var(--palette-neutral-950) 38%, transparent); }
.provenance-content { font:var(--font-size-sm) / 1.45 var(--font-family-body); }
.provenance-content > header {
  display:flex; justify-content:space-between; align-items:center; gap:10px; padding:10px 14px;
}
.provenance-content[data-judgment="true"] > header { position:sticky; z-index:1; inset-block-start:0; background:var(--color-card); }
.provenance-content > header > div { min-width:0; }
.provenance-content h2 { font-size:var(--font-size-lg); margin:0; overflow-wrap:anywhere; }
.provenance-category { display:block; color:var(--color-muted); font-size:var(--font-size-xs); }
.provenance-graph {
  position:relative; isolation:isolate; display:grid; gap:24px; padding:14px;
  background:var(--color-bg); border-block:1px solid var(--color-line);
}
.provenance-connections {
  position:absolute; inset:0; width:100%; height:100%; fill:none; stroke:var(--color-muted);
  stroke-width:1.25; stroke-linecap:round; stroke-linejoin:round; pointer-events:none;
}
.provenance-definition-edge { stroke:var(--color-accent); }
.provenance-definition-edge path:first-child { stroke-dasharray:3 3; }
.provenance-layers { display:grid; gap:24px; min-width:0; }
.provenance-layers[data-direct="true"] { grid-template-columns:repeat(2,minmax(0,1fr)); gap:12px; }
.provenance-sources { position:relative; display:grid; grid-template-columns:repeat(var(--source-columns), minmax(0,1fr)); gap:6px; }
.provenance-sources[data-grouped="true"] { padding:6px; border:1px solid var(--color-line); border-radius:var(--radius-md); background:var(--color-tint); }
.provenance-steps { position:relative; display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:22px; align-items:stretch; }
.provenance-graph[data-operation="false"] .provenance-steps { grid-template-columns:minmax(0,1fr); }
.provenance-node {
  position:relative; display:grid; align-content:center; gap:2px; min-width:0; min-height:44px; padding:6px 8px;
  border:1px solid var(--color-line); border-radius:var(--radius-md); text-align:start; overflow-wrap:anywhere;
  background:var(--color-card); color:var(--color-fg); font:inherit; cursor:pointer;
}
.provenance-node:hover, .provenance-node[aria-pressed="true"] { border-color:var(--color-accent); }
.provenance-node[aria-pressed="true"] { box-shadow:inset 0 0 0 1px var(--color-accent); }
.provenance-node[data-node="definition"] { border-style:dashed; background:var(--color-accent-bg); }
.provenance-result { background:var(--color-tint); }
.provenance-graph[data-operation="true"] .provenance-result { width:calc((100% - 22px) / 2); }
.provenance-graph[data-judgment="true"] .provenance-layers {
  grid-template-columns:repeat(2,minmax(0,1fr)); gap:24px 9px;
}
.provenance-graph[data-judgment="true"] .provenance-steps { display:contents; }
.provenance-graph[data-judgment="true"] .provenance-sources { grid-area:1 / 1; grid-template-columns:minmax(0,1fr); }
.provenance-graph[data-judgment="true"] [data-node="definition"] { grid-area:1 / 2; }
.provenance-graph[data-judgment="true"] .provenance-layers:not(:has(.provenance-sources)) [data-node="definition"],
.provenance-graph[data-judgment="true"] .provenance-layers:not(:has([data-node="definition"])) .provenance-sources { grid-area:1 / 1 / 2 / -1; }
.provenance-graph[data-judgment="true"] [data-node="operation"] { grid-area:2 / 1 / 3 / -1; }
.provenance-graph[data-judgment="true"] .provenance-result { width:100%; }
.provenance-node-summary { color:var(--color-muted); }
.provenance-node-action { color:var(--color-accent); font-weight:var(--font-weight-medium); }
.provenance-result strong { font-size:var(--font-size-lg); }
.provenance-comparisons { display:flex; flex-wrap:wrap; align-items:center; gap:6px; padding:8px 14px; border-bottom:1px solid var(--color-line); }
.provenance-comparisons .provenance-node { width:auto; }
.provenance-detail, .provenance-key { display:flex; flex-wrap:wrap; align-items:baseline; gap:4px 12px; padding:8px 14px; }
.provenance-detail { min-height:44px; overflow-wrap:anywhere; }
.provenance-detail a { color:var(--color-accent); }
.provenance-references { flex-basis:100%; margin:0; padding-inline-start:1.25em; }
.provenance-key { border-top:1px solid var(--color-line); color:var(--color-muted); font-size:var(--font-size-xs); }
.provenance-key span::before { content:""; display:inline-block; width:16px; margin-inline-end:5px; vertical-align:middle; border-top:1px solid; }
.provenance-key span:last-child::before { border-top:1px dashed var(--color-accent); }
@media (max-width:600px) {
  .provenance-dialog { inset:auto 0 0; margin:0; width:100%; max-width:none; max-height:90dvh; border-radius:12px 12px 0 0; }
  .provenance-node { padding-inline:5px; }
  .provenance-graph { padding-inline:9px; }
}
@media (pointer:coarse) {
  .provenance-trigger, .provenance-close { min-width:44px; min-height:44px; }
}
</style>
