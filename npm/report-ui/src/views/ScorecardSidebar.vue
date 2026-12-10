<script setup lang="ts">
/**
 * The scorecard page's list of every scorecard, most debt first, with a search and the open one marked.
 * Its parent supplies the enclosing section.
 */
import { hrefTo } from "../lib/nav";
import { computed, nextTick, onMounted, ref } from "vue";
import BasisIcon from "../components/BasisIcon.vue";
import JudgedMark from "../components/JudgedMark.vue";
import LockIcon from "../components/LockIcon.vue";
import { basisCounts } from "../lib/basis";
import { enc } from "../lib/href";
import { capsRepo, title } from "../lib/rings";
import { floorOf } from "../lib/rules";
import type { Summary } from "../lib/summary";
import { plural } from "../lib/words";
import type { ReportData } from "../types";
import NowrapLast from "./NowrapLast.vue";

const props = defineProps<{ data: ReportData; summary: Summary; active: string }>();
const ranked = computed(() => props.summary.rows);
const anyJudged = computed(() => ranked.value.some(r => basisCounts(((props.data.scorecards || {})[r.name] || {}).rules).judged));
const query = ref("");
// The list redraws as fresh rows on each search, so the browser does not anchor its scroll to a kept row.
const drawn = ref(0);
const nav = ref<HTMLElement>();
const more = ref(false);
const less = ref(false);
const topHidden = ref(true);

const shown = computed(() => {
  const D = props.data;
  const q = query.value.toLowerCase();
  const rows = ranked.value.filter(r => !q || r.name.toLowerCase().indexOf(q) >= 0 || title(D, r.name).toLowerCase().indexOf(q) >= 0 || (r.sc.trait || r.sc.kind || "").toLowerCase().indexOf(q) >= 0);
  const nStd = rows.filter(r => !r.compare).length;
  return rows.map((r, i) => {
    const c = r.compare ? (D.comparisons || {})[r.name] || null : null;
    const verdict = c ? (c.verdict || {})[(c.peers || [])[0]] || "unknown" : null;
    const debt = c ? (verdict === "unknown" ? "not measured" : verdict) : r.none > 0 ? r.none + " at none" : r.bronze > 0 ? r.bronze + " at bronze" : r.scored && r.topShare === 100 ? "✓ top level" : r.scored ? "✓ clear" : "not scored";
    const capped = !c && !r.none && !r.bronze && r.scored && r.topShare === 100 && capsRepo(D, r.name, floorOf(D, r.name));
    return {
      row: r,
      head: i === 0 && !r.compare ? plural(nStd, "scorecard") : null,
      compareHead: r.compare && (i === 0 || !rows[i - 1].compare) ? plural(rows.length - nStd, "comparison factor") + ", on " : null,
      debt,
      capped,
      cls: "debt " + (c ? (verdict === "behind" ? "bad" : verdict === "ahead" ? "ok" : "") : r.none > 0 ? "bad" : r.bronze > 0 || !r.scored ? "" : capped ? "capnote" : "ok"),
      marked: basisCounts(((D.scorecards || {})[r.name] || {}).rules),
    };
  });
});

function edges() {
  const n = nav.value;
  if (!n) return;
  more.value = n.scrollTop + n.clientHeight < n.scrollHeight - 4;
  less.value = n.scrollTop > 4;
  topHidden.value = n.scrollTop <= 4;
}
// v-model has already taken the new value; the list redraws before its edges are measured.
async function onInput() {
  drawn.value++;
  await nextTick();
  edges();
}
function clear() {
  query.value = "";
  drawn.value++;
}
function toTop() {
  const n = nav.value;
  if (!n) return;
  n.scrollTop = 0;
  const first = n.querySelector("a");
  if (first) first.focus({ preventScroll: true });
}
// The open scorecard is scrolled into the upper third of the list when it would be below the fold.
onMounted(() => requestAnimationFrame(() => {
  const n = nav.value;
  if (!n) return;
  const cur = n.querySelector<HTMLElement>("[aria-current]");
  if (cur) {
    const at = cur.getBoundingClientRect().top - n.getBoundingClientRect().top + n.scrollTop;
    if (at + cur.offsetHeight > n.clientHeight) {
      const want = at - n.clientHeight / 3;
      const base = n.getBoundingClientRect().top - n.scrollTop;
      const row = Array.from(n.querySelectorAll("a")).find(a => a.getBoundingClientRect().top - base >= want);
      n.scrollTop = row ? row.getBoundingClientRect().top - base - 4 : want;
    }
  }
  edges();
}));
</script>

<template>
  <div class="head"><h2>Scorecards</h2></div>
  <p class="sub" style="margin:0">{{ ranked.some(r => r.scored) ? "Most entities at none first" : "Nothing is scored yet" }}<span v-if="anyJudged">{{ " · " }}<span class="bicon judged"><BasisIcon basis="judged" /></span>{{ " has agent-judged rules · " }}<span class="bicon"><BasisIcon basis="measured" /></span>{{ " tool checks only" }}</span></p>
  <input type="search" placeholder="Find a scorecard by name or id…" aria-label="Find a scorecard" v-model="query" @input="onInput">
  <button class="link rank-top" :hidden="topHidden" @click="toTop">↑ Back to the top of the list</button>
  <nav ref="nav" :class="['rank', more ? 'more' : '', less ? 'less' : '']" aria-label="Scorecards, most debt first" @scroll="edges">
    <template v-for="gen in [drawn]" :key="gen">
      <template v-if="!shown.length">
        <div class="empty">No scorecards match.</div>
        <button class="link" @click="clear">Clear search</button>
      </template>
      <template v-else>
        <template v-for="item in shown" :key="item.row.name">
          <div v-if="item.head" class="rank-head">{{ item.head }}</div>
          <div v-if="item.compareHead" class="rank-head">{{ item.compareHead }}<a :href="hrefTo('compare')">the Compare tab →</a></div>
          <a :href="hrefTo('scorecard/' + enc(item.row.name))" :title="item.row.name + ' · ' + (item.row.sc.trait || item.row.sc.kind)" :aria-current="item.row.name === active ? 'true' : undefined"><span><NowrapLast
            v-if="item.marked.judged || item.marked.measured" :text="title(data, item.row.name)"><JudgedMark :data="data" :name="item.row.name" icon-only /></NowrapLast><template
            v-else>{{ title(data, item.row.name) }}</template></span><span :class="item.cls"><template v-if="item.capped"><LockIcon />{{ " caps the repository" }}</template><template v-else>{{ item.debt }}</template></span></a>
        </template>
      </template>
    </template>
  </nav>
</template>
