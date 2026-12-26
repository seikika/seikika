<script setup lang="ts">
import { computed } from "vue";
import { safeWebHref } from "@seikika/ui/entity";

const props = defineProps<{ value: unknown }>();
const items = computed(() => Array.isArray(props.value) ? props.value : [props.value]);
function record(value: unknown): value is Record<string, unknown> {
  return value != null && typeof value === "object" && !Array.isArray(value);
}
function display(value: unknown) {
  return typeof value === "string" ? value : JSON.stringify(value, null, 2);
}
</script>

<template>
  <div class="action-values">
    <div v-for="(item, index) in items" :key="index">
      <dl v-if="record(item)" class="action-facts">
        <template v-for="(field, key) in item" :key="key">
          <dt>{{ key }}</dt><dd><a v-if="safeWebHref(field)" :href="safeWebHref(field)" rel="noreferrer">{{ field }}</a><pre v-else>{{ display(field) }}</pre></dd>
        </template>
      </dl>
      <pre v-else>{{ display(item) }}</pre>
    </div>
  </div>
</template>
