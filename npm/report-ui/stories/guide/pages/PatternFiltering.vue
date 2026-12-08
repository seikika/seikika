<script setup lang="ts">
import { ref } from "vue";
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import Example from "../Example.vue";
import SpecTable from "../SpecTable.vue";
import CascadeSelect from "@seikika/ui/components/CascadeSelect.vue";
import Badge from "@seikika/ui/components/Badge.vue";
import type { CascadeNode } from "@seikika/ui/cascade-select";
import { OPERATORS, operatorsFor, type FieldType } from "../../../src/lib/cascade-filter";

const fields: [string, string, FieldType, string[]][] = [
  ["tier", "Tier", "text", ["critical", "standard"]],
  ["openIssues", "Open issues", "number", ["0", "3", "12"]],
  ["lastDeploy", "Last deploy", "date", ["2026-11-02", "2026-11-30"]],
  ["archived", "Archived", "boolean", ["true", "false"]],
];
const nodes: CascadeNode[] = fields.map(([value, label, type, values]) => ({
  value, label, children: operatorsFor(type).map(op => OPERATORS[op].needsInput
    ? { value: op, label: OPERATORS[op].label }
    : { value: op, label: OPERATORS[op].label, children: values.map(v => ({ value: v, label: v })) }),
}));
const path = ref<string[][]>([]);
const types: FieldType[] = ["text", "number", "date", "boolean"];
</script>

<template>
  <GuidePage kicker="Patterns" title="Filtering" lede="Filters build left to right: property, then how to compare, then the value. Equality picks from the values present; contains, greater than, less than, before and after ask for an operand."
    :sections="[['cascade', 'The cascade'], ['operators', 'Operators by field type'], ['chips', 'Chips'], ['everywhere', 'Every view, every count'], ['cel', 'CEL for everything else']]">
    <GuideSection id="cascade" title="The cascade">
      <Example layout="stack" :caption="path.length ? 'Chosen path: ' + path[0].join(' › ') : 'Choose a property, then an operator.'">
        <div style="max-width: 320px"><CascadeSelect v-model="path" label="Filter by" placeholder="Choose a property" :nodes="nodes" /></div>
      </Example>
    </GuideSection>
    <GuideSection id="operators" title="Operators by field type" intro="The type is inferred from the values in view: all finite numbers is number, all ISO dates is date, all booleans is boolean, otherwise text.">
      <SpecTable :head="['Field type', 'Operators']" :rows="types.map(t => [t, operatorsFor(t).map(op => OPERATORS[op].label.replace('…', '')).join(', ')])" />
    </GuideSection>
    <GuideSection id="chips" title="Chips" intro="Each filter shows as a removable chip in words. One filter per property; filters combine with AND.">
      <Example><Badge tone="accent">Tier is critical ×</Badge><Badge tone="accent">Open issues &gt; 3 ×</Badge><Badge tone="accent">Last deploy before 2026-11-15 ×</Badge></Example>
    </GuideSection>
    <GuideSection id="everywhere" title="Every view, every count">
      <ul>
        <li>A filter that applies to a view can be changed from that view: cards and grid open the same filter builder over the same saved filter.</li>
        <li>On a wide screen each condition is one row of aligned controls of one height (join, property, comparison, value, remove); it wraps only on narrow screens.</li>
        <li>Every count that stands for a set of entities links to the list filtered to that set: “24 gold” opens the kind at <code>?level=gold</code>, shown as a removable chip. A bar segment opens the same list on click, but is no focus target: it is too thin to hit, so the count beside it is the link keyboards and screen readers use.</li>
      </ul>
    </GuideSection>
    <GuideSection id="cel" title="CEL for everything else">
      <p>The catalog page keeps a CEL filter over <code>entity</code> for combinations the cascade does not express, such as OR or a nested field: <code>entity.ownership.status != 'verified'</code>.</p>
    </GuideSection>
  </GuidePage>
</template>
