<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import SpecTable from "../SpecTable.vue";
import Badge from "@seikika/ui/components/Badge.vue";
</script>

<template>
  <GuidePage kicker="Overview" title="Personas" lede="Three people read the report and the portal. Each page is designed for one of them first. Their top three needs are the acceptance bar for the report; docs/design/report-personas.md has the full write-up and the checks."
    :sections="[['people', 'The three readers'], ['map', 'Where each need is met']]">
    <GuideSection id="people" title="The three readers">
      <div class="sg-grid" style="--sg-min: 300px">
        <div class="sg-persona">
          <Badge class="sg-tag" tone="judged">Operator</Badge>
          <h3>Priya, portal operator</h3>
          <p>Owns the standards themselves. Wants to know whether each rule, scorecard, kind and field is tested, explained and decided, and to fix the weakest first.</p>
          <ol>
            <li>See the meta-standards apart from the standards, with their own index.</li>
            <li>Find the weakest meta-standard and what blocks its next level.</li>
            <li>Tell a judged result from a tool-checked one, and what no agent has assessed yet.</li>
          </ol>
        </div>
        <div class="sg-persona">
          <Badge class="sg-tag" tone="accent">Owner</Badge>
          <h3>Sam, service owner</h3>
          <p>Owns a team's services and repositories. Wants to improve what they own and see how it compares with other teams, kinds and sources.</p>
          <ol>
            <li>Narrow the report to their part of a large federation.</li>
            <li>Compare their group with others, weakest first.</li>
            <li>Filter and group entities by any property, including numbers and dates.</li>
          </ol>
        </div>
        <div class="sg-persona">
          <Badge class="sg-tag" tone="brand">Executive</Badge>
          <h3>Dana, CTO</h3>
          <p>Reads across everything, rarely clicks. Wants one honest status and the few numbers that explain it.</p>
          <ol>
            <li>One headline status with the reason, above the fold.</li>
            <li>Four numbers that summarise pass rate, top level, gaps and campaigns.</li>
            <li>Which groups and campaigns need attention, without reading a table of rules.</li>
          </ol>
        </div>
      </div>
    </GuideSection>
    <GuideSection id="map" title="Where each need is met" intro="Each row names the report surface that answers the need. The Pages stories show them with real data.">
      <SpecTable :head="['Persona', 'Need', 'Surface']" :rows="[
        ['Operator', 'Meta-standards apart', 'Rail: Standards and Meta-standards are separate entries; the meta index has its own introduction; the overview ends with a separate Meta-standards panel.'],
        ['Operator', 'Weakest first, what blocks it', 'Meta-standards index sorted weakest first with a Next line; scorecard pages list blockers per level.'],
        ['Operator', 'Judged vs checked vs not assessed', 'Agent-judged and Tool-checked marks; hatched bars and pills for not assessed yet.'],
        ['Owner', 'Narrow to my area', 'Scope tree in the rail, with counts, showing the federation hierarchy; filter field above 10 scopes.'],
        ['Owner', 'Compare with others', 'How groups compare on the overview: by owner, source or kind; weakest or strongest first.'],
        ['Owner', 'Filter by any property', 'Explorer side sheet; cascade filter with is, is not, contains, greater than, less than, before and after.'],
        ['CTO', 'One status', 'Overview hero: status word, repository level medal, the one sentence that caps it.'],
        ['CTO', 'Four numbers', 'KPI stat tiles under the hero.'],
        ['CTO', 'Where to look', 'Group standings, campaign cards on target or not, tracks furthest from goal first.'],
      ]" />
    </GuideSection>
  </GuidePage>
</template>
