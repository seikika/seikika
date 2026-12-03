<script setup lang="ts">
/**
 * One kind's entities, one row each with a level per scorecard that rates the kind. Five or more rows
 * at the same levels fold into one group, and the rows furthest behind come first.
 */
import { computed, ref, watch } from "vue";
import BasisBadge from "../components/BasisBadge.vue";
import JudgedMark from "../components/JudgedMark.vue";
import LevelBadge from "../components/LevelBadge.vue";
import MemberLinks from "../components/MemberLinks.vue";
import { unrunIn } from "../lib/bars";
import { basisCounts } from "../lib/basis";
import { kindCount, kindTitle } from "../lib/kinds";
import { shortId, title } from "../lib/rings";
import { isFailing } from "../lib/status";
import { unassessedIn } from "../lib/tracks";
import { fmt, plural } from "../lib/words";
import type { CatalogReport } from "../types";
import CatalogEntityRow from "./CatalogEntityRow.vue";
import CatalogLevelCell from "./CatalogLevelCell.vue";
import type { CatalogCell, CatalogRow } from "./catalog-types";

const props = defineProps<{ data: CatalogReport; kind: string; q: string; catalogIds?: ReadonlySet<string> }>();
const emit = defineEmits<{ clear: [] }>();

type Item =
  | { group: false; row: CatalogRow; n: 1; rank: number }
  | { group: true; label: string; cells: CatalogCell[]; spoken: boolean; members: CatalogRow[]; sized?: { order: string; first: string }; n: number; rank: number };

const D = computed(() => props.data);
const all = computed(() => (D.value.catalog || {})[props.kind] || []);
const showRole = computed(() => props.kind === "Scorecard" || props.kind === "Rule");
const inScope = (n: string, id: string) => Boolean(D.value.scores[n] && D.value.scores[n][id] && D.value.scores[n][id].level !== "skipped");

// What sizes an entity's failure: the first line of evidence on its first failing measured rule.
function worstEvidence(cols: string[], id: string) {
  for (const c of cols) {
    const s = ((D.value.scores || {})[c] || {})[id];
    if (!s) continue;
    for (const rule of Object.keys(s.rules || {})) {
      const ev = (s.evidence || {})[rule];
      if (isFailing(s.rules[rule]) && typeof (s.measures || {})[rule] === "number" && ev) return String(Array.isArray(ev) ? ev[0] : ev).split("\n")[0];
    }
  }
  return "";
}

const ids = computed(() => {
  const q = props.q.toLowerCase();
  return all.value.filter(id => {
    const name = D.value.metaDetails[id] && D.value.entityOverview?.[id]?.title;
    return (!props.catalogIds || props.catalogIds.has(id))
      && (!q || id.toLowerCase().includes(q) || typeof name === "string" && name.toLowerCase().includes(q));
  });
});
const kindCards = computed(() => Object.keys(D.value.scorecards || {})
  .filter(n => all.value.some(id => inScope(n, id)))
  .sort((a, b) => title(D.value, a).localeCompare(title(D.value, b))));
const cols = computed(() => kindCards.value.slice(0, 4));
const allUnrun = computed(() => {
  const out: Record<string, boolean> = {};
  for (const n of cols.value) {
    const scoped = all.value.filter(id => inScope(n, id));
    out[n] = scoped.length > 1 && scoped.every(id => unrunIn(D.value.scorecards[n], D.value.scores[n][id]).length > 0);
  }
  return out;
});
const tpl = computed(() => "minmax(0,1fr)" + (cols.value.length ? " repeat(" + cols.value.length + ",minmax(96px,176px))" : " auto"));
const hasMark = (n: string) => {
  const bc = basisCounts(((D.value.scorecards || {})[n] || {}).rules);
  return Boolean(bc.judged || bc.measured);
};

function rowOf(id: string): CatalogRow {
  const short = (D.value.metaDetails[id] && D.value.entityOverview?.[id]?.title as string | undefined) || shortId(id);
  const cells = cols.value.map(n => {
    const sc = D.value.scores[n] && D.value.scores[n][id];
    const level = sc && sc.level !== "skipped" ? sc.level : null;
    return {
      name: n, level, quiet: allUnrun.value[n],
      unassessed: level ? unassessedIn(D.value, n, id) : false,
      unrun: level ? unrunIn(D.value.scorecards[n], sc) : [],
      sc: title(D.value, n),
      judged: Boolean(basisCounts(((D.value.scorecards || {})[n] || {}).rules).judged),
    };
  });
  const lvls = cols.value.filter(n => inScope(n, id)).map(n => title(D.value, n) + ": " + D.value.scores[n][id].level);
  // Rows whose cells would draw the same are at the same levels.
  const sig = cells.map(c => c.level ? c.level + (c.unassessed ? "/u" : c.unrun.length ? "/r:" + c.unrun.join(", ") : "") : "-").join("|");
  return { id, short, cells, spoken: lvls.length ? ". " + lvls.join(", ") : "", sig };
}

const items = computed(() => {
  const built = ids.value.map(rowOf);
  const sigCount: Record<string, number> = {};
  for (const b of built) sigCount[b.sig] = (sigCount[b.sig] || 0) + 1;
  const grouped: Record<string, boolean> = {};
  const out: Item[] = [];
  // Furthest behind first, as on a scorecard page: rows at none, then rows below their top level.
  const rankOf = (id: string) => cols.value.reduce((n, c) => {
    const s = ((D.value.scores || {})[c] || {})[id];
    if (!s || s.level === "skipped") return n;
    const lv = ((D.value.scorecards || {})[c] || {}).levels || [];
    return n + (s.level === "none" ? 1000 : 0) + (lv.length && s.level !== lv[lv.length - 1] ? 1 : 0);
  }, 0);
  for (const b of built) {
    if (!cols.value.length || sigCount[b.sig] < 5) {
      out.push({ group: false, row: b, n: 1, rank: rankOf(b.id) });
      continue;
    }
    if (grouped[b.sig]) continue;
    grouped[b.sig] = true;
    const members = built.filter(x => x.sig === b.sig);
    // A group that fails a measured rule (lines over a limit, findings) lists its furthest-off member first.
    const off = (id: string) => cols.value.reduce((n, c) => {
      const s = ((D.value.scores || {})[c] || {})[id];
      return n + Object.keys((s && s.rules) || {}).reduce((m, rule) => {
        const v = (s!.measures || {})[rule];
        return m + (isFailing(s!.rules[rule]) && typeof v === "number" ? v : 0);
      }, 0);
    }, 0);
    const sized = members.some(x => off(x.id) > 0);
    if (sized) members.sort((x, y) => off(y.id) - off(x.id));
    const first = members[0].id;
    const levelOf = (c: string) => ((D.value.scores || {})[c] || {})[first];
    const atNone = cols.value.every(c => !levelOf(c) || levelOf(c).level === "skipped" || levelOf(c).level === "none")
      && cols.value.some(c => levelOf(c) && levelOf(c).level === "none");
    out.push({
      group: true,
      label: kindCount(D.value, props.kind, members.length) + (atNone ? " at none " : " at the same levels "),
      cells: b.cells,
      spoken: Boolean(b.spoken),
      members,
      sized: sized ? { order: "one file is furthest off", first: worstEvidence(cols.value, first) } : undefined,
      n: members.length,
      rank: rankOf(b.id),
    });
  }
  out.sort((a, b) => b.rank - a.rank);
  return out;
});

const limit = ref(60);
// Each new name filter or page size draws the rows afresh, so a group opened before folds again.
const draw = ref(0);
watch(() => props.q, () => { draw.value++; });
function showAll() {
  limit.value = Infinity;
  draw.value++;
}
const paged = computed(() => items.value.slice(0, limit.value));
const hidden = computed(() => items.value.slice(paged.value.length).reduce((n, o) => n + o.n, 0));
const shownCells = computed(() => paged.value.flatMap(o => o.group ? [...o.cells, ...o.members.flatMap(m => m.cells)] : o.row.cells));
const hollowJudged = computed(() => shownCells.value.some(c => c.level && c.unassessed));
const hollowUnrun = computed(() => shownCells.value.some(c => c.level && !c.unassessed && c.unrun.length));
const judgedCols = computed(() => cols.value.filter(n => basisCounts(((D.value.scorecards || {})[n] || {}).rules).judged > 0));
const dashed = computed(() => {
  const unrun = cols.value.filter(n => allUnrun.value[n]);
  return unrun.length ? "Every level on the " + unrun.map(n => title(D.value, n)).join(" and ") + (unrun.length > 1 ? " scorecards" : " scorecard") + " is provisional here: checks it needs were not run in this build." : "";
});
const basisWords = (n: string) => {
  const bc = basisCounts(((D.value.scorecards || {})[n] || {}).rules);
  const total = bc.measured + bc.judged;
  return {
    basis: bc.judged ? "judged" as const : "measured" as const,
    text: " " + (bc.judged === total || !bc.judged ? "all " + plural(total, "rule") : bc.judged + " of " + plural(total, "rule") + ", the rest tool-checked"),
  };
};
</script>

<template>
  <div>
    <template v-if="!ids.length">
      <div class="empty">{{ q ? "No entities match “" + q + "”." : "No entities match the filter." }}</div>
      <button v-if="q" class="link" @click="emit('clear')">Clear filter</button>
    </template>
    <template v-else>
      <div v-if="judgedCols.length || dashed" class="sub basis-note">
        <p v-if="judgedCols.length"><b>{{ "How it's decided: " }}</b><template v-for="(n, i) in cols" :key="n">{{ (i ? " · " : "") + title(data, n) + " " }}<BasisBadge
          :basis="basisWords(n).basis" />{{ basisWords(n).text }}</template></p>
        <p v-if="dashed"><b>{{ "Has it run: " }}</b>{{ dashed }}</p>
      </div>
      <template v-if="cols.length">
        <div class="ehdr" :style="'grid-template-columns:' + tpl" aria-hidden="true">
          <span>{{ kindTitle(data, kind) }}</span>
          <span v-for="n in cols" :key="n" :title="n">{{ title(data, n) }}<template v-if="hasMark(n)">{{ " " }}<JudgedMark :data="data" :name="n" /></template><span
            v-if="allUnrun[n]" class="unassessed-tag unrun" style="display:block" title="Every level in this column rests on checks not run in this build: it holds only if they pass">all provisional: not run</span></span>
        </div>
        <div v-if="hollowJudged || hollowUnrun" class="hollow-key">
          <b>Levels that may not hold:</b>
          <span v-if="hollowJudged"><LevelBadge level="bronze" vacuous="unjudged" label="level bronze, not assessed" />{{ " no agent has reviewed it yet" }}</span>
          <span v-if="hollowUnrun"><LevelBadge level="bronze" vacuous="unrun" label="level bronze, provisional" />{{ " checks it needs were not run in this build" }}</span>
        </div>
      </template>
      <template v-for="item in paged" :key="draw + (item.group ? ' g:' + item.members[0].id : ' ' + item.row.id)">
        <template v-if="item.group">
          <details class="egroup">
            <summary class="erow cols" :style="'grid-template-columns:' + tpl">
              <div class="name">{{ item.label }}<span class="chev" aria-hidden="true">›</span></div>
              <CatalogLevelCell v-for="c in item.cells" :key="c.name" :cell="c" :hidden="item.spoken" />
            </summary>
            <div class="egroup-members"><CatalogEntityRow v-for="row in item.members" :key="row.id" :data="data" :row="row" :tpl="tpl" :show-role="showRole" /></div>
          </details>
          <MemberLinks :ids="item.members.map(m => m.id)" :sized="item.sized" />
        </template>
        <CatalogEntityRow v-else :data="data" :row="item.row" :tpl="tpl" :show-role="showRole" />
      </template>
      <p v-if="kindCards.length > cols.length" class="sub">{{ plural(kindCards.length - cols.length, "more scorecard") + " rate " + kind + "; open an entity to see them." }}</p>
      <div v-if="hidden" class="more"><button class="link" @click="showAll">{{ "Show all " + fmt(ids.length) + " (" + fmt(hidden) + " more)" }}</button></div>
    </template>
  </div>
</template>
