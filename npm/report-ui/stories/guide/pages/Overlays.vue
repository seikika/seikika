<script setup lang="ts">
import { ref } from "vue";
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import Example from "../Example.vue";
import SpecTable from "../SpecTable.vue";
import Button from "@seikika/ui/components/Button.vue";
import SideSheet from "@seikika/ui/components/SideSheet.vue";

const wide = ref(false);
const narrow = ref(false);
</script>

<template>
  <GuidePage kicker="Components" title="Overlays" lede="Secondary work happens in a side sheet so the page stays where it was. The sheet is an Ark UI dialog: focus is trapped while open and returns to the button that opened it."
    :sections="[['sheet', 'Side sheet'], ['when', 'When to use one'], ['props', 'Props']]">
    <GuideSection id="sheet" title="Side sheet">
      <Example caption="wide (1040px) from the end for tables and explorers; narrow (360px) from the start for navigation such as scope.">
        <Button variant="primary" @click="wide = true">Open a wide sheet</Button>
        <Button @click="narrow = true">Open a narrow sheet from the start</Button>
      </Example>
      <SideSheet v-model:open="wide" title="Explore catalog" description="Filter, group and compare every entity in scope.">
        <p>Wide sheets hold the explorer, previews of actions and long evidence lists.</p>
      </SideSheet>
      <SideSheet v-model:open="narrow" title="Scope" side="start" size="narrow">
        <p>Narrow sheets hold navigation on screens under 1100px.</p>
      </SideSheet>
    </GuideSection>
    <GuideSection id="when" title="When to use one">
      <SpecTable :head="['Use a side sheet for', 'Use a page for']" :rows="[
        ['Exploring or filtering while keeping your place', 'Anything a reader would link to or bookmark'],
        ['Previewing an action before running it', 'The result of the action'],
        ['Choosing a scope on a small screen', 'Reading a scorecard or an entity'],
      ]" />
    </GuideSection>
    <GuideSection id="props" title="Props">
      <SpecTable :head="['Prop', 'Type', 'Default']" :code="[0, 1, 2]" :rows="[
        ['v-model:open', 'boolean', 'false'], ['title', 'string', '—'], ['description', 'string', '—'],
        ['side', 'end | start', 'end'], ['size', 'wide | narrow', 'wide'],
      ]" />
    </GuideSection>
  </GuidePage>
</template>
