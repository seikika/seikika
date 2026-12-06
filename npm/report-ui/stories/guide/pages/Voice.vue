<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import DoDont from "../DoDont.vue";
import SpecTable from "../SpecTable.vue";
</script>

<template>
  <GuidePage kicker="Overview" title="Voice and content" lede="Seikika speaks like a careful reviewer: plain, specific, and honest about what it does not know. The same rules apply to the docs, the report and error messages."
    :sections="[['rules', 'Rules'], ['words', 'Words we use'], ['examples', 'Examples']]">
    <GuideSection id="rules" title="Rules">
      <ol>
        <li><strong>Conclusion first.</strong> Lead with the verdict, then the evidence. "Needs attention: Proving value is furthest from its goal."</li>
        <li><strong>Name the thing and the fix.</strong> An error names the field and what to do. A status names what was counted and against what.</li>
        <li><strong>Say what is unknown.</strong> "Not assessed by an agent yet" is a result, not an absence. Never round unknown up to pass.</li>
        <li><strong>Sentence case everywhere.</strong> Headings, buttons and tabs: "Explore catalog", not "Explore Catalog".</li>
        <li><strong>Numbers with their unit.</strong> "8 of 13 standards", "38% at none". Use tabular figures in tables.</li>
        <li><strong>No time estimates, no hype.</strong> No "simply", "just", "blazing", or promises about effort.</li>
      </ol>
    </GuideSection>
    <GuideSection id="words" title="Words we use">
      <SpecTable :head="['Say', 'Not', 'Why']" :rows="[
        ['Standard', 'Scorecard (to readers)', 'A scorecard is the file; a standard is what a reader holds the work to.'],
        ['Meta-standard', 'Meta-scorecard, quality check', 'It rates a standard, and gold means well-formed, not passed.'],
        ['Level: none, bronze, silver, gold', 'Score, grade', 'Levels are ordinal and named; there is no hidden number.'],
        ['Not assessed yet', 'Unknown, N/A, pending', 'Says what is missing and that it can change.'],
        ['Agent-judged / Tool-checked', 'AI, automated', 'Names how the evidence was produced.'],
        ['Scope', 'Filter (for the federation)', 'Scope chooses where you are; a filter narrows what you see there.'],
      ]" />
    </GuideSection>
    <GuideSection id="examples" title="Examples">
      <DoDont do="Name the field and the fix." dont="Blame the reader or hide the field.">
        <template #do><p class="sk-error" style="margin: 0">Enter a baseline path. Save the findings file in Git, then try again.</p></template>
        <template #dont><p class="sk-error" style="margin: 0">Invalid input!</p></template>
      </DoDont>
      <div style="height: var(--space-4)" />
      <DoDont do="State the verdict and its cause in one sentence." dont="Lead with a number the reader cannot interpret.">
        <template #do><p style="margin: 0"><strong>Capped at bronze:</strong> Third-party actions pinned has no silver level yet.</p></template>
        <template #dont><p style="margin: 0">Score: 0.62 (threshold 0.7)</p></template>
      </DoDont>
    </GuideSection>
  </GuidePage>
</template>
