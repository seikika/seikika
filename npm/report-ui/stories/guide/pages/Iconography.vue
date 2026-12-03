<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import SpecTable from "../SpecTable.vue";
import Example from "../Example.vue";
import ReportContent from "../../../src/ReportContent.vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import BrandMark from "@seikika/ui/components/BrandMark.vue";
import { basisBadge, basisIcon, lockIcon } from "../../../src/lib/basis";
import { medal } from "../../../src/lib/bars";
</script>

<template>
  <GuidePage kicker="Foundations" title="Iconography" lede="Few icons, each with one meaning, always beside a word. Icons are inline SVG drawn with currentColor on a 12 or 16 unit grid, so they inherit the text color and work offline."
    :sections="[['set', 'The set'], ['rules', 'Rules']]">
    <GuideSection id="set" title="The set">
      <div class="seikika-report" style="min-block-size: 0">
        <div class="sg-grid" style="--sg-min: 240px">
          <Example caption="Agent-judged: an agent's written assessment decided it."><ReportContent as="span" :build="() => basisIcon('judged')" /><ReportContent as="span" :build="() => basisBadge('judged')" /></Example>
          <Example caption="Tool-checked: a tool or a check measured it."><ReportContent as="span" :build="() => basisIcon('measured')" /><ReportContent as="span" :build="() => basisBadge('measured')" /></Example>
          <Example caption="Standard and meta-standard: what a scorecard rates."><RoleMark role="standard" /><RoleMark role="meta" /></Example>
          <Example caption="Locked: a level that needs something the owner has not defined."><ReportContent as="span" :build="() => lockIcon()" /> <span>blocked by a missing level</span></Example>
          <Example caption="Medals: the level of an entity or the repository."><ReportContent as="span" :build="() => ['none', 'bronze', 'silver', 'gold'].map(l => medal(l, 40))" /></Example>
          <Example caption="Brand mark: identity only, never a control."><BrandMark :size="28" /></Example>
        </div>
      </div>
      <SpecTable style="margin-top: var(--space-4)" :head="['Glyph', 'Meaning', 'Where']" :rows="[
        ['✦ four-point star', 'Agent-judged', 'Rule and scorecard rows, legends'],
        ['Gauge', 'Tool-checked', 'Rule and scorecard rows, legends'],
        ['Ladder', 'Standard (rates the work)', 'RoleMark'],
        ['Framed ladder', 'Meta-standard (rates a standard)', 'RoleMark'],
        ['Hatch ▨', 'Not assessed by an agent yet', 'Bars, pills, legends'],
        ['Dotted circle ◌', 'Provisional: checks not run in this build', 'Pills'],
        ['Chevron › ▾', 'Expand, drill in', 'Tree, grid groups, disclosure'],
        ['Arrow →', 'Go to another page', 'End of a link only'],
      ]" />
    </GuideSection>
    <GuideSection id="rules" title="Rules">
      <ul>
        <li>Every icon has a visible word beside it, or an accessible name when it stands alone in a button.</li>
        <li>Draw with <code>currentColor</code>; never color an icon differently from its label.</li>
        <li>Do not add an icon library. A new glyph needs a meaning that no existing glyph has, and a line in this table.</li>
      </ul>
    </GuideSection>
  </GuidePage>
</template>
