<script setup lang="ts">
/**
 * See which technologies the organization advises, and which it moves away from.
 * @pageId tech-radar
 * @audience contributor
 * @task choose-technology
 * @alternative search - Search finds one technology by name; this compares all of them.
 */
import { computed, watch } from "vue";
import PageHeader from "@seikika/ui/components/PageHeader.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { usePortalQuery } from "../graphql";
import { layout, places, reach, type Entry } from "../radar";
import PortalStatus from "./PortalStatus.vue";

const props = defineProps<{ snapshot?: string | number | null }>();
const { result, reload } = usePortalQuery(() => ["Radar"], { retryUnavailable: true });
watch(() => props.snapshot, () => reload());

const RADIUS = 300;
const items = computed<{ id: string; fields: Record<string, unknown> }[]>(() => result.value?.status === 200 ? result.value.body.items : []);
const entries = computed(() => items.value.filter(i => typeof i.fields.ringOrder === "number" && typeof i.fields.quadrantOrder === "number")
  .map(i => ({ ...i.fields, id: i.id }) as unknown as Entry));
const left = computed(() => items.value.length - entries.value.length);
const dots = computed(() => layout(entries.value, RADIUS));
const rings = computed(() => places(entries.value, "ringOrder", "ring"));
const quadrants = computed(() => places(entries.value, "quadrantOrder", "quadrant"));
const lines = computed(() => quadrants.value.length < 2 ? [] : quadrants.value.map((_, i) => {
  const turn = i * 2 * Math.PI / quadrants.value.length;
  return { x: RADIUS * Math.sin(turn), y: -RADIUS * Math.cos(turn) };
}));
const lists = computed(() => quadrants.value.map((name, q) => ({
  name,
  rings: rings.value.map((ring, r) => ({ name: ring, dots: dots.value.filter(d => d.quadrantOrder === q && d.ringOrder === r) })).filter(r => r.dots.length),
})).filter(q => q.rings.length));
const MOVED = { in: "moved in", out: "moved out", stayed: "" } as const;
const moved = (move: Entry["moved"]) => move ? MOVED[move] ?? "" : "";
const href = (id: string) => "#entity/" + encodeURIComponent(id);
</script>

<template>
  <div class="view">
    <PageHeader heading="h2" title="Tech radar" />
    <PortalStatus v-if="result?.status !== 200" :result="result" loading="Loading the radar…" @retry="reload" />
    <p v-else-if="!entries.length" class="sub" role="status">The radar has no entries available to you. Ask the portal operator which technology feed is connected and whether you have access. <button type="button" @click="reload">Check again</button></p>
    <template v-else>
      <!-- The lists below hold everything the drawing shows, so a screen reader reads only those. -->
      <svg class="portal-radar" :viewBox="[-RADIUS - 4, -RADIUS - 4, 2 * RADIUS + 8, 2 * RADIUS + 8].join(' ')" aria-hidden="true">
        <circle v-for="(ring, i) in [...rings].reverse()" :key="'c' + i" class="portal-radar-ring" r="1" :transform="'scale(' + reach(rings.length - 1 - i, rings.length, RADIUS) + ')'" />
        <line v-for="(end, i) in lines" :key="'l' + i" class="portal-radar-line" x1="0" y1="0" :x2="end.x" :y2="end.y" />
        <text v-for="(ring, i) in rings" :key="'t' + i" class="portal-radar-name" x="0" :y="-reach(i, rings.length, RADIUS) + 16">{{ ring }}</text>
        <a v-for="dot in dots" :key="dot.id" :href="href(dot.id)" tabindex="-1" class="portal-radar-dot" :data-ring="Math.min(dot.ringOrder, 3)">
          <title>{{ dot.title }}</title>
          <circle :cx="dot.x" :cy="dot.y" r="11" />
          <text :x="dot.x" :y="dot.y + 4">{{ dot.number }}</text>
        </a>
      </svg>
      <div class="portal-radar-lists">
        <SectionCard v-for="quadrant in lists" :key="quadrant.name" :title="quadrant.name" heading="h3">
          <template v-for="ring in quadrant.rings" :key="ring.name">
            <h4>{{ ring.name }}</h4>
            <ul>
              <li v-for="dot in ring.dots" :key="dot.id">
                <span class="sub">{{ dot.number }}</span> <a :href="href(dot.id)">{{ dot.title }}</a><span v-if="moved(dot.moved)" class="sub"> · {{ moved(dot.moved) }}</span>
              </li>
            </ul>
          </template>
        </SectionCard>
      </div>
      <p v-if="left" class="sub">{{ left }} {{ left === 1 ? "technology is" : "technologies are" }} left out, with no ring or quadrant.</p>
    </template>
  </div>
</template>
