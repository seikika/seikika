<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import { tokens } from "../tokens";

const radius = tokens("radius");
const shadow = tokens("shadow");
</script>

<template>
  <GuidePage kicker="Foundations" title="Shape and elevation" lede="Small radii and almost no shadow. A page is paper on a desk: cards are separated by a hairline, and only things that float above the page (sheets, popovers, tooltips) cast a shadow."
    :sections="[['radius', 'Radius'], ['elevation', 'Elevation']]">
    <GuideSection id="radius" title="Radius">
      <div class="sg-grid" style="--sg-min: 180px">
        <div v-for="t in radius" :key="t.path" class="sg-persona">
          <div :style="{ height: '72px', background: 'var(--color-tint)', border: '1px solid var(--color-line-strong)', borderRadius: t.value }" />
          <code>{{ t.css }} · {{ t.value }}</code><span class="sub">{{ t.description }}</span>
        </div>
      </div>
    </GuideSection>
    <GuideSection id="elevation" title="Elevation" intro="In dark, shadows are dropped: surfaces step up in lightness instead (bg, card, raised).">
      <div class="sg-grid" style="--sg-min: 220px">
        <div v-for="t in shadow" :key="t.path" class="sg-persona" :style="{ boxShadow: `var(${t.css})`, border: 0, background: 'var(--color-raised)' }">
          <strong><code>{{ t.css }}</code></strong><span class="sub">{{ t.description }}</span>
        </div>
      </div>
    </GuideSection>
  </GuidePage>
</template>
