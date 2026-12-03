<script setup lang="ts">
import { computed } from "vue";
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import DoDont from "../DoDont.vue";
import SpecTable from "../SpecTable.vue";
import Badge from "@seikika/ui/components/Badge.vue";
import { contrast, hex, tokens } from "../tokens";

const semantic = tokens("color").filter(t => t.type === "color" && t.path.split(".").length === 2);
const groups: [string, string[]][] = [
  ["Surfaces", ["bg", "card", "tint", "raised", "ink"]],
  ["Text", ["fg", "muted", "subtle", "on-ink"]],
  ["Lines", ["line", "line-strong"]],
  ["Interaction", ["accent", "accent-strong", "accent-bg", "focus"]],
  ["Brand", ["brand", "brand-bg"]],
  ["Status", ["success", "success-bg", "danger", "danger-bg", "warning", "warning-bg", "judged", "judged-bg"]],
];
const byName = Object.fromEntries(semantic.map(t => [t.path.slice(6), t]));
const ramps = ["neutral", "vermilion", "blue", "green", "red", "amber", "violet"].map(name => [name, tokens("palette." + name)] as const);
const medal = tokens("color.medal");
const category = tokens("color.category");
const TEXT = ["fg", "muted", "subtle", "accent", "success", "danger", "warning", "judged"];
const rows = computed(() => TEXT.flatMap(fg => (["light", "dark"] as const).map(scheme => {
  const [bg, card, tint] = ["bg", "card", "tint"].map(s => contrast(hex(fg, scheme), hex(s, scheme)));
  return [fg, scheme, bg.toFixed(2), card.toFixed(2), tint.toFixed(2), Math.min(bg, card, tint) >= 7 ? "AAA" : Math.min(bg, card, tint) >= 4.5 ? "AA" : "fails"];
})));
</script>

<template>
  <GuidePage kicker="Foundations" title="Color" lede="Paper and ink carry the page. Calibration blue means you can act. Vermilion means the brand or where you are. Status colors mean a result and nothing else. Every value below is read from the DTCG token files."
    :sections="[['semantic', 'Semantic colors'], ['contrast', 'Contrast'], ['medals', 'Levels'], ['category', 'Categories'], ['palette', 'Palette'], ['rules', 'Rules']]">
    <GuideSection id="semantic" title="Semantic colors" intro="Use these in components, always through their CSS variable. Each swatch shows light and dark.">
      <template v-for="[group, names] in groups" :key="group">
        <h3>{{ group }}</h3>
        <div class="sg-grid" style="--sg-min: 200px">
          <div v-for="name in names" :key="name" class="sg-swatch">
            <div style="display: grid; grid-template-columns: 1fr 1fr">
              <div class="sg-swatch-fill" :style="{ background: byName[name].value }"><span>{{ byName[name].value }}</span></div>
              <div class="sg-swatch-fill" :style="{ background: byName[name].dark }"><span>{{ byName[name].dark }}</span></div>
            </div>
            <div class="sg-swatch-meta"><strong><code>{{ byName[name].css }}</code></strong><span>{{ byName[name].description }}</span></div>
          </div>
        </div>
      </template>
    </GuideSection>
    <GuideSection id="contrast" title="Contrast" intro="Computed here from the token values; the token check fails the build if any pair drops under 4.5:1.">
      <SpecTable :head="['Text token', 'Scheme', 'on bg', 'on card', 'on tint', 'Grade']" :code="[0]" :rows="rows" />
    </GuideSection>
    <GuideSection id="medals" title="Levels" intro="Medal colors belong to levels only. Each fill has an ink partner for text on light surfaces.">
      <div class="sg-grid" style="--sg-min: 160px">
        <div v-for="t in medal" :key="t.path" class="sg-swatch">
          <div class="sg-swatch-fill" :style="{ background: t.value }"><span>{{ t.value }}</span></div>
          <div class="sg-swatch-meta"><strong><code>{{ t.css }}</code></strong><span>dark {{ t.dark }}</span></div>
        </div>
      </div>
    </GuideSection>
    <GuideSection id="category" title="Categories" intro="Eight hues for things that have no order: federation sources, kinds in a chart legend. Never for levels or status. Assign in order and keep an assignment stable across a page.">
      <div class="sg-ramp">
        <div v-for="(t, i) in category" :key="t.path" :style="{ background: t.value }"><span>{{ i + 1 }}</span><span>{{ t.value }}</span></div>
      </div>
    </GuideSection>
    <GuideSection id="palette" title="Palette" intro="Raw ramps. Components never use these directly; semantic tokens and theme mappings (Starlight, the homepage) do.">
      <template v-for="[name, ramp] in ramps" :key="name">
        <p class="sg-ramp-name">{{ name }}</p>
        <div class="sg-ramp">
          <div v-for="t in ramp" :key="t.path" :style="{ background: t.value }"><span>{{ t.path.split('.').pop() }}</span><span>{{ t.value }}</span></div>
        </div>
      </template>
    </GuideSection>
    <GuideSection id="rules" title="Rules">
      <DoDont do="Use status colors only for results: pass, fail, unknown, judged." dont="Use vermilion (brand) for an error. Brand and failure must never be confused.">
        <template #do><Badge tone="danger">2 failing</Badge><Badge tone="success">passes</Badge></template>
        <template #dont><Badge tone="brand">2 failing</Badge></template>
      </DoDont>
      <div style="height: var(--space-4)" />
      <DoDont do="Pair every color with a word or a shape." dont="Rely on hue alone, such as a red dot with no label.">
        <template #do><span class="seikika-level" data-level="bronze">bronze</span><span class="seikika-status" data-status="fail">fail</span></template>
        <template #dont><span style="display: inline-block; width: 10px; height: 10px; border-radius: 50%; background: var(--color-danger)" /></template>
      </DoDont>
    </GuideSection>
  </GuidePage>
</template>
