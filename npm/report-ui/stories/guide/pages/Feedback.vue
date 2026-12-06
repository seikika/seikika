<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import Example from "../Example.vue";
import SpecTable from "../SpecTable.vue";
import Callout from "@seikika/ui/components/Callout.vue";
import EmptyState from "@seikika/ui/components/EmptyState.vue";
import Tooltip from "@seikika/ui/components/Tooltip.vue";
import Button from "@seikika/ui/components/Button.vue";
</script>

<template>
  <GuidePage kicker="Components" title="Feedback" lede="Callouts interrupt on purpose, empty states explain an absence, tooltips add a hint that is never the only copy. Field errors live with their field (see Fields)."
    :sections="[['callout', 'Callout'], ['empty', 'Empty state'], ['tooltip', 'Tooltip'], ['choose', 'Which one'], ['props', 'Props']]">
    <GuideSection id="callout" title="Callout" intro="@seikika/ui/components/Callout.vue · .sk-callout with data-tone.">
      <div class="sg-grid" style="--sg-min: 320px">
        <Callout tone="info" title="Meta-standards rate the standards themselves">Gold means a standard is well-formed, not that the work passed.</Callout>
        <Callout tone="success" title="On target">Skills to silver reached its 80% target.</Callout>
        <Callout tone="warning" title="Provisional">2 checks this level needs were not run in this build.</Callout>
        <Callout tone="danger" title="Could not load Commerce" role="alert">The child portal did not answer. Its 120 entities are left out of every count.</Callout>
        <Callout tone="judged" title="Not assessed yet">245 rules have no agent assessment. Run seikika assess brief.</Callout>
      </div>
    </GuideSection>
    <GuideSection id="empty" title="Empty state">
      <Example surface="bg"><EmptyState title="No assessments yet" style="width: 100%">Brief an agent with <code>seikika assess brief</code>, then run <code>seikika assess check</code>.</EmptyState></Example>
    </GuideSection>
    <GuideSection id="tooltip" title="Tooltip" intro="Ark UI tooltip. Opens after 300ms on hover or focus; Escape closes.">
      <Example><Tooltip text="Rated by an agent's written assessment"><Button size="sm">Hover or focus me</Button></Tooltip></Example>
    </GuideSection>
    <GuideSection id="choose" title="Which one">
      <SpecTable :head="['Situation', 'Use']" :rows="[
        ['A field value the reader can fix', 'Field error under the field (sk-error), aria-invalid on the field'],
        ['A list or view with nothing in it', 'EmptyState with the one next step'],
        ['Part of the data could not load', 'Callout tone=danger role=alert, saying what is left out'],
        ['Something the reader should know before reading on', 'Callout tone=info'],
        ['A definition or a hint', 'Tooltip, with the same text reachable elsewhere'],
      ]" />
    </GuideSection>
    <GuideSection id="props" title="Props">
      <SpecTable :head="['Component', 'Prop', 'Type', 'Default']" :code="[1, 2, 3]" :rows="[
        ['Callout', 'tone', 'info | success | warning | danger | judged', 'info'],
        ['Callout', 'title', 'string', '—'],
        ['Callout', 'role', 'note | status | alert', 'note'],
        ['EmptyState', 'title', 'string', '—'],
        ['Tooltip', 'text', 'string', '—'],
        ['Tooltip', 'placement', 'top | bottom | left | right', 'top'],
      ]" />
    </GuideSection>
  </GuidePage>
</template>
