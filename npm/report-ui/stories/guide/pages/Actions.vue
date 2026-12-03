<script setup lang="ts">
import { ref } from "vue";
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import Example from "../Example.vue";
import DoDont from "../DoDont.vue";
import SpecTable from "../SpecTable.vue";
import Button from "@seikika/ui/components/Button.vue";

const order = ref("weakest");
</script>

<template>
  <GuidePage kicker="Components" title="Actions" lede="Buttons do something; links go somewhere. A region has at most one primary button. Segmented controls switch how the same content is shown."
    :sections="[['button', 'Button'], ['segmented', 'Segmented control'], ['usage', 'Usage'], ['props', 'Props']]">
    <GuideSection id="button" title="Button" intro="@seikika/ui/components/Button.vue · class .sk-button with data-variant and data-size.">
      <div class="sg-grid" style="--sg-min: 260px">
        <Example caption="primary: ink on paper. The one main action." code='<Button variant="primary">Run checks</Button>'><Button variant="primary">Run checks</Button></Example>
        <Example caption="secondary: the default. Outlined." code="<Button>Preview</Button>"><Button>Preview</Button></Example>
        <Example caption="ghost: toolbars and bars." code='<Button variant="ghost">Columns</Button>'><Button variant="ghost">Columns</Button></Example>
        <Example caption="quiet: inside text and dense rows." code='<Button variant="quiet">Show all 22</Button>'><Button variant="quiet">Show all 22</Button></Example>
        <Example caption="sm: dense toolbars; still a 28px target." code='<Button size="sm">Reset view</Button>'><Button size="sm">Reset view</Button><Button size="sm" variant="primary">Apply</Button></Example>
        <Example caption="disabled and pressed states."><Button disabled>Disabled</Button><Button aria-pressed="true">Pinned</Button></Example>
      </div>
    </GuideSection>
    <GuideSection id="segmented" title="Segmented control" intro="Class .sk-segmented on a group of toggle buttons, with aria-pressed on the current one. For two to four mutually exclusive views of the same data.">
      <Example :caption="'Selected: ' + order" code='<div class="sk-segmented" role="group" aria-label="Order">&#10;  <button aria-pressed="true">Weakest first</button> …&#10;</div>'>
        <div class="sk-segmented" role="group" aria-label="Order">
          <button type="button" :aria-pressed="order === 'weakest'" @click="order = 'weakest'">Weakest first</button>
          <button type="button" :aria-pressed="order === 'strongest'" @click="order = 'strongest'">Strongest first</button>
        </div>
      </Example>
    </GuideSection>
    <GuideSection id="usage" title="Usage">
      <DoDont do="One primary per region; everything else secondary or ghost." dont="Several primaries side by side: nothing reads as the main action.">
        <template #do><Button variant="primary">Run</Button><Button>Preview</Button><Button variant="ghost">Cancel</Button></template>
        <template #dont><Button variant="primary">Run</Button><Button variant="primary">Preview</Button><Button variant="primary">Cancel</Button></template>
      </DoDont>
    </GuideSection>
    <GuideSection id="props" title="Props">
      <SpecTable :head="['Prop', 'Type', 'Default', 'Description']" :code="[0, 1, 2]" :rows="[
        ['variant', 'primary | secondary | ghost | quiet', 'secondary', 'Visual weight'],
        ['size', 'sm | md', 'md', 'sm for dense toolbars'],
        ['href', 'string', '—', 'Renders an anchor styled as a button'],
        ['type', 'button | submit | reset', 'button', 'Native type'],
        ['disabled', 'boolean', 'false', 'Shown, not actionable'],
      ]" />
    </GuideSection>
  </GuidePage>
</template>
