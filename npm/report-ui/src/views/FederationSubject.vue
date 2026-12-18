<script setup lang="ts">
import PublicationTrace from "./PublicationTrace.vue";
import { publicationTrace } from "../model/subjects";
import { computed, ref } from "vue";
import type { CatalogReport } from "../types";
import { kindTitle } from "../lib/kind-title";
import { fieldLabel } from "../lib/kind-display";
import { compare, count, entityPath, labels, link, paginate, publication, type Directory, type Subject } from "../lib/federation-directory";
import ObservationFields from "./ObservationFields.vue";
import RuleEvidence from "./RuleEvidence.vue";
import PracticeBar from "./PracticeBar.vue";
import DirectoryPager from "./DirectoryPager.vue";

const props = defineProps<{ data: CatalogReport; index: Directory; subject: Subject; page?: string }>();
const publisher = computed(() => props.data.sources?.[props.subject.source]);
const kind = (row: Subject) => kindTitle(props.data,row.kind);
const counts = (row: Subject) => count(row.findings.map(f => f.item));
const sourcePeers = computed(() => props.index.bySource.get(props.subject.source)?.filter(s =>
  s.id !== props.subject.id && s.kind !== props.subject.kind) ?? []);
// Field matches are navigation suggestions, never inferred ownership or
// evidence. Only link an exact, unambiguous title from this catalog.
const related = computed(() => {
  const names = new Map<string, Subject | null>();
  for (const s of props.index.subjects.values()) names.set(s.label, names.has(s.label) ? null : s);
  const found = new Map<string, { row: Subject; via: string[] }>();
  for (const [key, value] of Object.entries(props.subject.fields)) {
    const values = Array.isArray(value) ? value : typeof value === "string" ? value.split(", ") : [];
    for (const label of values) {
      const row = names.get(label);
      if (!row || row.id === props.subject.id) continue;
      const match = found.get(row.id) ?? { row, via: [] as string[] };
      match.via.push(fieldLabel(key));
      found.set(row.id,match);
    }
  }
  return [...found.values()].sort((a,b) => b.via.length - a.via.length);
});
const failures = (s: Subject) => s.findings.filter(f => f.item.state === 'fail');
const affected = computed(() => related.value.filter(({row}) => failures(row).length));
const relatedHeading = ref<HTMLElement>();
const referenceHeading = ref<HTMLElement>();
const localHeading = ref<HTMLElement>();
function jump(target?: HTMLElement) {
  target?.focus({preventScroll:true});
  target?.scrollIntoView({block:"start"});
}
const paged = computed(() => paginate([...related.value].sort((a,b) =>
  Number(!!failures(b.row).length) - Number(!!failures(a.row).length)),props.page));
const localChecks = computed(() => sourcePeers.value.flatMap(peer => peer.findings.filter(f =>
  f.group.publishers.size === 1).map(f => ({ peer, ...f }))).slice(0,4));
const matching = computed(() => related.value.filter(m => m.via.length > 1).slice(0,3));
const peersOf = (row: Subject) => props.index.bySource.get(row.source)?.filter(s =>
  s.id !== props.subject.id && s.kind !== row.kind) ?? [];
function references(row: Subject) {
  return Object.fromEntries(Object.entries(row.fields).filter(([,v]) =>
    Array.isArray(v) && v.some(t => typeof t === 'string' && /^https:\/\//.test(t))));
}
const highlights = computed(() => references(props.subject));
const observations = computed(() => Object.entries(props.subject.fields)
  .filter(([k,v]) => Array.isArray(v) && v.length && !Object.hasOwn(highlights.value,k)));
const raw = computed(() => Object.fromEntries(Object.entries(props.subject.fields).filter(([,v]) => !Array.isArray(v))));
const change = (params: Record<string,string>) => link(entityPath(props.subject.id),params);
const section = (evidence: string) => change(props.page ? {evidence, page:props.page} : {evidence});
</script>

<template>
  <div>
    <p class="fd-overline"><a :href="link('catalog/'+encodeURIComponent(subject.kind))">{{ kind(subject) }}</a></p>
    <h2>{{ subject.label }}</h2>
    <p class="fd-lead">{{ data.kinds?.[subject.kind]?.description }}</p>
    <PublicationTrace v-if="publisher" :trace="publicationTrace(data,subject.source)" />
    <p class="fd-small">Source report · <a :href="publication(subject.source)">{{ publisher?.title || subject.source }}</a></p>
    <p class="fd-small">Observer identity is unverified. A report name does not establish endorsement.</p>
    <div v-if="matching.length" class="fd-links">
      <template v-for="{row,via} in matching" :key="row.id">
        <a :href="link(entityPath(row.id))">{{ via.join(' · ') }} · {{ row.label }} →</a>
        <template v-if="peersOf(row).length <= 4">
          <a v-for="peer in peersOf(row)" :key="peer.id" :href="link(entityPath(peer.id))">{{ kind(peer) }} · {{ peer.label }} →</a>
        </template>
      </template>
    </div>
    <div v-if="sourcePeers.length && sourcePeers.length <= 12" class="fd-links">
      <strong>In this publication</strong>
      <a v-for="s in sourcePeers" :key="s.id" :href="link(entityPath(s.id))">{{ kind(s) }} · {{ s.label }} →</a>
    </div>
    <div v-if="localChecks.length || Object.keys(highlights).length" class="fd-links">
      <a v-if="Object.keys(highlights).length" :href="section('references')" @click.exact="jump(referenceHeading)">
        Record references · {{ Object.keys(highlights).map(key => fieldLabel(key)).join(" · ") }} ↓
      </a>
      <a v-if="localChecks.length" :href="section('separate')" @click.exact="jump(localHeading)">Separate checks · {{ localChecks.length }} ↓</a>
    </div>
    <button v-if="related.length > 1 && affected.length && paged.page === 1 && related.length > matching.length" type="button" @click="jump(relatedHeading)">
      See related records with failed checks · {{ affected.length }} of {{ related.length }} ↓
    </button>
    <div v-if="subject.findings.length" class="fd-panel">
      <div class="fd-between"><h3>Checks on this {{ kind(subject).toLowerCase() }}</h3>
        <PracticeBar :counts="counts(subject)" /></div>
      <p v-if="counts(subject).pass === subject.findings.length" class="fd-achieved">
        <strong>{{ subject.findings.length }} of {{ subject.findings.length }} checks passed</strong> on this record.
      </p>
      <p v-if="counts(subject).skipped && localChecks.length === 1" class="fd-small">
        <a :href="section('separate')" @click.exact="jump(localHeading)">On {{ localChecks[0].peer.label }} · {{ localChecks[0].group.title }} · {{ labels[localChecks[0].item.state] }}</a>
        is a separate result. It does not change the unevaluated checks here.
      </p>
      <article v-for="{group,item} in subject.findings" :key="JSON.stringify([item.card,group.key])" class="fd-result">
        <div class="fd-between"><a :href="link('rule/'+encodeURIComponent(item.card)+'/'+encodeURIComponent(group.key))"><strong>{{ group.title }}</strong></a>
          <strong><i :data-state="item.state" />{{ labels[item.state] }}</strong></div>
        <PublicationTrace v-if="item.source !== subject.source" :trace="publicationTrace(data,item.source)" compact />
        <RuleEvidence :group="group" :item="item" compact />
        <p v-if="group.description">{{ group.description }}</p>
        <p v-if="item.state === 'fail' && group.rule.fix"><strong>Next step</strong> · {{ group.rule.fix }}</p>
        <p v-if="item.state === 'unknown'">No definitive result was reported for this rule.</p>
        <p v-if="group.why && !item.evidence.length && group.publishers.size === 1" class="fd-small">{{ group.why }}</p>
        <div class="fd-links">
          <a v-if="item.state === 'skipped' && Object.keys(highlights).length" :href="section('references')" @click.exact="jump(referenceHeading)">Inspect this record’s references →</a>
          <a v-if="group.items.length > 1" :href="compare(group,{entity:item.id})">Compare {{ group.items.length }} {{ kind(subject).toLowerCase() }} results →</a>
          <a v-if="item.source !== subject.source" :href="publication(item.source)">{{ item.publisher }}</a>
        </div>
      </article>
    </div>
    <p v-else>No published check results for this record.</p>
    <aside v-if="localChecks.length" class="fd-panel">
      <h3 ref="localHeading" data-record-section="separate" tabindex="-1">Separate checks in this publication</h3>
      <p>These results describe another record. They do not change the verdict above.</p>
      <div v-for="{peer,group,item} in localChecks" :key="JSON.stringify([peer.id,item.card,group.key])" class="fd-result">
        <a :href="link(entityPath(peer.id))">{{ peer.label }}</a>
        <div class="fd-between"><a :href="link('scorecard/'+encodeURIComponent(item.card))">{{ group.title }}</a>
          <strong><i :data-state="item.state" />{{ labels[item.state] }}</strong></div>
        <p v-if="group.why">{{ group.why }}</p>
        <RuleEvidence :group="group" :item="item" compact />
        <template v-if="Object.keys(references(peer)).length">
          <p class="fd-small">References for {{ peer.label }} · The publication does not assign these links to individual rules.</p>
          <ObservationFields :fields="references(peer)" />
        </template>
      </div>
    </aside>
    <template v-if="Object.keys(highlights).length">
      <div class="fd-reference-context">
        <h3 ref="referenceHeading" data-record-section="references" tabindex="-1">Record references</h3>
        <div class="fd-between">
          <strong>{{ subject.label }}</strong>
          <PracticeBar v-if="subject.findings.length" :counts="counts(subject)" />
        </div>
        <div class="fd-small">
          <a :href="publication(subject.source)">{{ publisher?.title || subject.source }}</a>
          <template v-if="localChecks.length === 1">
            <br><a :href="section('separate')" @click.exact="jump(localHeading)">Separate check · {{ localChecks[0].group.title }} · {{ labels[localChecks[0].item.state] }}</a>
          </template>
        </div>
        <p class="fd-small">A declaration alone cannot establish execution or change a verdict.</p>
      </div>
      <ObservationFields :fields="highlights" />
    </template>
    <template v-if="related.length && related.length > matching.length">
      <h3 ref="relatedHeading" tabindex="-1">Related records · {{ related.length }}</h3>
      <p v-if="affected.length"><strong>{{ affected.length }} of {{ related.length }} with failed checks</strong> · Listed first</p>
      <p class="fd-small">Exact matches to catalog titles. Each bar shows the checks on that record, with its own scope.</p>
      <a v-for="{row,via} in paged.rows" :key="row.id" class="fd-row" :href="link(entityPath(row.id))">
        <strong>{{ row.label }}</strong><span>{{ via.join(" · ") }}</span>
        <div v-if="row.findings.length">
          <PracticeBar :counts="counts(row)" />
          <small v-for="f in failures(row)" :key="f.item.card + f.group.key">
            Failed · {{ f.group.title }}
          </small>
        </div>
      </a>
      <DirectoryPager :pager="paged" :change="change" />
    </template>
    <h3>Published evidence</h3>
    <p class="fd-small">These fields describe this record. A declaration alone cannot confirm execution or effectiveness.</p>
    <ObservationFields v-if="observations.length" :fields="Object.fromEntries(observations)" />
    <details :open="!observations.length && !Object.keys(highlights).length"><summary>All reported values</summary>
      <ObservationFields :fields="raw" />
    </details>
    <details class="fd-note">
      <summary>Record identity and provenance</summary>
      <code>{{ subject.id }}</code>
      <ObservationFields v-if="data.entities?.[subject.id]?.provenance" :fields="data.entities[subject.id].provenance!" />
    </details>
  </div>
</template>
