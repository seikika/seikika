<script setup lang="ts">
import PageHeader from "./PageHeader.vue";
import { principalLabel, type EntityOverview } from "./entity";

/** Displays an entity's identity, ownership, and links with slots for portal-specific details. */
interface Props {
  /** Entity to display. Use `entityOverview` to prepare it from catalog fields. */
  entity: EntityOverview;
  /** Destination for the owner link. Omit it to display the owner as text. */
  ownerHref?: string;
  /** Owner's name as readers know it, such as "Payments". Defaults to the ID without its kind. */
  ownerLabel?: string;
  /** Heading level for the built-in header. Defaults to `h1`. */
  heading?: "h1" | "h2";
  /** Snapshot ID displayed in the built-in metadata. Omit it to hide the snapshot label. */
  snapshot?: string | number | null;
}
defineProps<Props>();
</script>

<template>
  <article class="seikika-entity">
    <slot name="breadcrumbs" />
    <slot name="header">
      <PageHeader :title="entity.title" :description="entity.description" :heading="heading">
        <template #meta>
          <slot name="meta"><p class="seikika-meta">
            <code v-if="entity.id !== entity.title">{{ entity.id }} · </code>{{ entity.kind }}
            <template v-if="snapshot != null"> · <span class="asof">as of snapshot <code>{{ snapshot }}</code></span></template>
          </p></slot>
        </template>
        <template #actions><slot name="header-actions" /></template>
      </PageHeader>
    </slot>
    <div v-if="entity.owner || entity.ownershipStatus || entity.links.length || $slots.facts" class="seikika-entity-meta">
      <p v-if="entity.owner || entity.ownershipStatus">
        <strong>Owner</strong>{{ " " }}
        <template v-if="entity.owner">
          <a v-if="ownerHref" :href="ownerHref" :title="entity.owner">{{ ownerLabel ?? principalLabel(entity.owner) }}</a>
          <span v-else :title="entity.owner">{{ ownerLabel ?? principalLabel(entity.owner) }}</span>
        </template>
        <template v-else>Unassigned</template>
        <span v-if="entity.ownershipStatus" class="seikika-meta"> ({{ entity.ownershipStatus }})</span>
      </p>
      <slot name="facts" />
      <ul v-if="entity.links.length" aria-label="Entity links">
        <li v-for="link in entity.links" :key="link.href"><a :href="link.href">{{ link.label }}</a></li>
      </ul>
    </div>
    <slot />
    <slot name="scorecards" />
    <slot name="actions" />
  </article>
</template>
