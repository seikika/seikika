<script setup lang="ts">
/**
 * How a scorecard or a campaign stood on each day. A scorecard stacks its entities by level. A
 * campaign draws the percentage that met it, with its target.
 */
import { computed, ref } from "vue";
import { usePortalRequest } from "../requests";
import { areas, ceiling, changes, percent, points, type Day, type Series } from "../history";

const props = defineProps<{ scorecard?: string; campaign?: string; levels?: { level: string; color: string }[]; snapshot?: string | number | null }>();
const PERIODS = [30, 90, 365];
const back = ref(90);
const { result, loading } = usePortalRequest(() =>
  (props.campaign ? "/v1/campaigns/" + encodeURIComponent(props.campaign) : "/v1/scorecards/" + encodeURIComponent(props.scorecard ?? ""))
  + "/history?days=" + back.value, { revalidate: true, scope: () => props.snapshot });
const body = computed(() => result.value?.status === 200 ? result.value.body as { days: Day[]; targetPercent?: number } : null);
const days = computed(() => body.value?.days ?? []);
const series = computed<Series[]>(() => props.campaign
  ? [{ key: "meeting", label: "Meet the goal", color: "var(--accent)" }]
  // A level that no entity was on needs no place in the legend.
  : (props.levels ?? []).filter(l => days.value.some(d => d.levels?.[l.level])).map(l => ({ key: l.level, label: l.level, color: l.color })));
const counted = computed(() => points(days.value, series.value));
/** What is drawn: counts, or for a campaign the percentage, since its scope changes too. */
const drawn = computed(() => props.campaign
  ? counted.value.map(p => ({ day: p.day, total: 100, values: [percent(p.values[0], p.total)] })) : counted.value);
const top = computed(() => props.campaign ? 100 : ceiling(drawn.value));
const shapes = computed(() => areas(drawn.value, top.value));
const target = computed(() => props.campaign ? body.value?.targetPercent : undefined);
const table = computed(() => changes(counted.value));

const date = (day: string) => new Date(day + "T00:00:00Z").toLocaleDateString([], { day: "numeric", month: "short", year: "numeric", timeZone: "UTC" });
const at = ref<number>();
const shown = computed(() => at.value == null ? undefined : counted.value[Math.min(at.value, counted.value.length - 1)]);
const last = computed(() => counted.value.length - 1);
const place = computed(() => ((Math.min(at.value ?? 0, last.value) + 0.5) / counted.value.length) * 100);
function said(p: { day: string; values: number[]; total: number }) {
  return date(p.day) + ": " + (props.campaign ? p.values[0] + " of " + p.total + " meet the goal (" + percent(p.values[0], p.total) + "%)"
    : series.value.map((s, i) => p.values[i] + " " + s.label).join(", "));
}
function point(event: PointerEvent) {
  const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
  at.value = Math.max(0, Math.min(last.value, Math.floor(((event.clientX - box.left) / box.width) * counted.value.length)));
}
function key(event: KeyboardEvent) {
  const from = at.value ?? last.value;
  const to = { ArrowLeft: from - 1, ArrowRight: from + 1, Home: 0, End: last.value }[event.key];
  if (event.key === "Escape") at.value = undefined;
  if (to == null) return;
  event.preventDefault();
  at.value = Math.max(0, Math.min(last.value, to));
}
</script>

<template>
  <!-- A portal without Postgres keeps no history, so it shows nothing here. -->
  <section v-if="result && result.status !== 404" class="portal-trend" :aria-busy="loading">
    <div class="portal-trend-head">
      <h3>Over time</h3>
      <div v-if="body" role="group" aria-label="Period">
        <button v-for="n in PERIODS" :key="n" type="button" class="sk-button" data-size="sm" :aria-pressed="back === n" @click="back = n; at = undefined">{{ n === 365 ? "1 year" : n + " days" }}</button>
      </div>
    </div>
    <p v-if="!body" class="sub" role="status">The history of results could not be read.</p>
    <p v-else-if="!days.length" class="sub">Nothing was recorded in this period.</p>
    <p v-else-if="days.length === 1" class="sub">Results are recorded since {{ date(days[0].day) }}. The chart starts on the second day.</p>
    <template v-else>
      <ul v-if="series.length > 1" class="portal-trend-key">
        <li v-for="s in [...series].reverse()" :key="s.key"><i :style="{ background: s.color }" aria-hidden="true"></i>{{ s.label }}</li>
      </ul>
      <div class="portal-trend-plot">
        <span class="portal-trend-top sub" aria-hidden="true">{{ top }}{{ campaign ? "%" : "" }}</span>
        <span class="portal-trend-zero sub" aria-hidden="true">0</span>
        <div class="portal-trend-area" role="slider" tabindex="0" :aria-label="(campaign ? 'Share that met the goal' : 'Entities by level') + ' on each day'"
          :aria-valuemin="1" :aria-valuemax="days.length" :aria-valuenow="(at ?? last) + 1" :aria-valuetext="said(counted[Math.min(at ?? last, last)])"
          @pointermove="point" @pointerdown="point" @pointerleave="at = undefined" @focus="at ??= last" @blur="at = undefined" @keydown="key">
          <svg :viewBox="'0 0 ' + days.length + ' ' + top" preserveAspectRatio="none" aria-hidden="true">
            <path v-for="(d, i) in shapes" :key="series[i].key" :d="d" :style="{ fill: series[i].color }" :class="{ wash: campaign }" />
          </svg>
          <span v-if="target" class="portal-trend-target" :style="{ bottom: target + '%' }"><span>Target {{ target }}%</span></span>
          <template v-if="shown">
            <span class="portal-trend-line" :style="{ left: place + '%' }"></span>
            <div class="portal-trend-tip" :class="{ left: place > 50 }" :style="{ left: place + '%' }">
              <strong>{{ date(shown.day) }}</strong>
              <span v-if="campaign">{{ shown.values[0] }} of {{ shown.total }} meet the goal ({{ percent(shown.values[0], shown.total) }}%)</span>
              <template v-else><span v-for="(s, i) in [...series].reverse()" :key="s.key"><i :style="{ background: s.color }"></i><b>{{ shown.values[series.length - 1 - i] }}</b> {{ s.label }}</span></template>
            </div>
          </template>
        </div>
        <span class="portal-trend-from sub">{{ date(days[0].day) }}</span>
        <span class="portal-trend-to sub">{{ date(days[last].day) }}</span>
      </div>
      <details>
        <summary>The days on which it changed</summary>
        <div class="portal-trend-table">
          <table>
            <thead><tr><th scope="col">Day</th><th v-for="s in series" :key="s.key" scope="col">{{ s.label }}</th><th scope="col">In scope</th></tr></thead>
            <tbody><tr v-for="p in table" :key="p.day"><th scope="row">{{ date(p.day) }}</th><td v-for="(v, i) in p.values" :key="i" :data-label="series[i].label">{{ v }}</td><td data-label="in scope">{{ p.total }}</td></tr></tbody>
          </table>
        </div>
      </details>
    </template>
    <p v-if="body && days.length" class="sub">Counts the entities that you may see now. Days are in UTC.</p>
  </section>
</template>
