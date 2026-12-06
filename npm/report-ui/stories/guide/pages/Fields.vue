<script setup lang="ts">
import { ref } from "vue";
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import Example from "../Example.vue";
import SpecTable from "../SpecTable.vue";
import Button from "@seikika/ui/components/Button.vue";

const path = ref("");
const touched = ref(false);
</script>

<template>
  <GuidePage kicker="Components" title="Fields" lede="Native inputs and selects, skinned by the kit. A label is always visible; an error says what to enter and sits under its field."
    :sections="[['inputs', 'Inputs and selects'], ['errors', 'Validation'], ['classes', 'Classes']]">
    <GuideSection id="inputs" title="Inputs and selects">
      <Example layout="stack">
        <label class="sk-field"><span class="sk-label">Find in view</span><input class="sk-input" type="search" placeholder="Name or id" /></label>
        <label class="sk-field"><span class="sk-label">Kind</span><select class="sk-select"><option>All kinds</option><option>Service</option></select></label>
        <label style="display: flex; gap: 8px; align-items: center"><input type="checkbox" /> Limit to entities on this page</label>
      </Example>
    </GuideSection>
    <GuideSection id="errors" title="Validation" intro="Validate on submit, then live. aria-invalid on the field, aria-describedby to the message.">
      <Example layout="stack">
        <form style="display: grid; gap: 8px; max-width: 420px" @submit.prevent="touched = true">
          <label class="sk-field" for="sg-path"><span class="sk-label">Baseline path</span></label>
          <div class="sk-field"><input id="sg-path" v-model="path" :aria-invalid="touched && !path ? 'true' : undefined" aria-describedby="sg-path-error" /></div>
          <p v-if="touched && !path" id="sg-path-error" class="sk-error">Enter a baseline path. Save the findings file in Git, then try again.</p>
          <div><Button type="submit" variant="primary">Save baseline</Button></div>
        </form>
      </Example>
    </GuideSection>
    <GuideSection id="classes" title="Classes">
      <SpecTable :head="['Class', 'Use']" :code="[0]" :rows="[
        ['.sk-input, .sk-select', 'Branded text field and select, 36px'],
        ['.sk-field', 'Label and control stacked'],
        ['.sk-label', 'Field label, 13px semibold'],
        ['.sk-error', 'Field error text in danger'],
        ['.sk-note', 'Neutral note, such as a permission limit'],
        ['(bare select or input inside .seikika-ui)', 'Gets a quiet default skin with zero specificity'],
      ]" />
    </GuideSection>
  </GuidePage>
</template>
