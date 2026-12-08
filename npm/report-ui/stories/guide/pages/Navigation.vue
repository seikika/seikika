<script setup lang="ts">
import { ref } from "vue";
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import Example from "../Example.vue";
import SpecTable from "../SpecTable.vue";
import ScopeTree from "@seikika/ui/components/ScopeTree.vue";
import type { ScopeNode } from "@seikika/ui/scope-tree";

const scope = ref("payments");
const big = ref("");
const nodes: ScopeNode[] = [{ value: "__all__", label: "Whole federation", count: 4210, children: [
  { value: "eng", label: "Engineering", count: 3100, children: [
    { value: "commerce", label: "Commerce", count: 1200, children: [{ value: "payments", label: "Payments", count: 480 }, { value: "checkout", label: "Checkout", count: 720 }] },
    { value: "platform", label: "Platform", count: 1900, children: [{ value: "infra", label: "Infrastructure", count: 1100 }, { value: "devex", label: "Developer experience", count: 800, note: "Unavailable" }] },
  ] },
  { value: "data", label: "Data", count: 1110, children: [{ value: "ml", label: "Machine learning", count: 610 }, { value: "warehouse", label: "Warehouse", count: 500 }] },
] }];
</script>

<template>
  <GuidePage kicker="Components" title="Navigation" lede="The rail holds two things, in this order: the views of the report, grouped; and the scope, as a tree. On a large federation the tree is the map."
    :sections="[['rail', 'Rail'], ['disclosure', 'Disclosures'], ['scope', 'Scope tree'], ['props', 'Props']]">
    <GuideSection id="rail" title="Rail" intro=".sk-rail-group, .sk-rail-heading, .sk-rail-item. The current item gets aria-current (or aria-selected in a tablist) and the vermilion checkpoint.">
      <Example surface="bg">
        <div style="width: 264px">
          <div class="sk-rail-group"><span class="sk-rail-heading">Report</span>
            <a class="sk-rail-item" href="#rail" aria-current="page">Overview</a>
            <a class="sk-rail-item" href="#rail">Campaigns <span class="sk-badge" data-variant="count">5</span></a></div>
          <div class="sk-rail-group"><span class="sk-rail-heading">Standards</span>
            <a class="sk-rail-item" href="#rail">Standards <span class="sk-badge" data-variant="count">29</span></a>
            <a class="sk-rail-item" href="#rail">Meta-standards <span class="sk-badge" data-variant="count">10</span></a></div>
        </div>
      </Example>
    </GuideSection>
    <GuideSection id="disclosure" title="Disclosures in the rail">
      <ul>
        <li>An item with children is itself the disclosure: the Catalog row carries a chevron at its end, past its count, so every label keeps one left edge. No separate “2 kinds” row.</li>
        <li>The work's catalog starts open; the meta-catalog and the Meta-standards group start closed. A section opens by itself while the reader is inside it and otherwise remembers their choice.</li>
        <li>Show a count only where it is hard to take in at a glance: a list of ten kinds or fewer needs no total, and a longer one shows it in its filter (“Filter 24 kinds”).</li>
        <li>The chevron is a real button with <code>aria-expanded</code> and a name (“Hide catalog kinds”); collapsed tabs drop out of the arrow-key order.</li>
      </ul>
    </GuideSection>
    <GuideSection id="scope" title="Scope tree" intro="@seikika/ui/components/ScopeTree.vue on the Ark UI tree view. Counts are entities. The first two levels and the path to the selection start open. From 10 nodes a filter field appears and keeps each match's ancestors.">
      <div class="sg-grid" style="--sg-min: 300px">
        <Example surface="bg" layout="stack" :caption="'Selected: ' + scope"><ScopeTree v-model="scope" :nodes="nodes" label="Scope" /></Example>
        <Example surface="bg" layout="stack" caption="Filter at 3 nodes, to show the filter field."><ScopeTree v-model="big" :nodes="nodes" label="Scope" :filter-at="3" /></Example>
      </div>
    </GuideSection>
    <GuideSection id="props" title="Props">
      <SpecTable :head="['Component', 'Prop', 'Type', 'Default']" :code="[1, 2, 3]" :rows="[
        ['ScopeTree', 'v-model', 'string', '\'\''], ['ScopeTree', 'nodes', 'ScopeNode[]', '—'], ['ScopeTree', 'label', 'string', '—'],
        ['ScopeTree', 'showLabel', 'boolean', 'true'], ['ScopeTree', 'filterAt', 'number', '10'],
        ['AppShell', 'navLabel', 'string', 'Sections'], ['AppShell', '#bar, #nav, default', 'slots', '—'],
      ]" />
    </GuideSection>
  </GuidePage>
</template>
