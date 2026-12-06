<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import Example from "../Example.vue";
import SpecTable from "../SpecTable.vue";
import Callout from "@seikika/ui/components/Callout.vue";
import EmptyState from "@seikika/ui/components/EmptyState.vue";
</script>

<template>
  <GuidePage kicker="Patterns" title="Empty, loading and error" lede="Every view has five states. Each one says what happened and what to do next, in the place the content would have been."
    :sections="[['states', 'The five states'], ['examples', 'Examples']]">
    <GuideSection id="states" title="The five states">
      <SpecTable :head="['State', 'Show', 'Live region']" :rows="[
        ['Loading', 'A one-line status (“Applying filter…”) where the result will be; no spinner for under 300ms', 'role=status'],
        ['Empty', 'EmptyState with the reason and one next step', 'role=status'],
        ['Partial', 'The content, plus a danger callout naming what is left out', 'role=alert'],
        ['Restricted', 'A neutral note naming who can grant access', 'role=status'],
        ['Error', 'A danger callout with the cause and a retry', 'role=alert'],
      ]" />
    </GuideSection>
    <GuideSection id="examples" title="Examples">
      <div class="sg-grid" style="--sg-min: 320px">
        <Example layout="stack" caption="Loading"><p role="status" style="margin: 0; color: var(--color-muted)">Applying filter…</p></Example>
        <Example layout="stack" caption="Empty"><EmptyState title="No entities match these filters">Remove a filter or widen the scope.</EmptyState></Example>
        <Example layout="stack" caption="Partial"><Callout tone="danger" title="Commerce is unavailable" role="alert">Its 1,200 entities are left out of every count on this page.</Callout></Example>
        <Example layout="stack" caption="Restricted"><p class="sk-note" role="status">This report is restricted. Ask a portal operator for access.</p></Example>
      </div>
    </GuideSection>
  </GuidePage>
</template>
