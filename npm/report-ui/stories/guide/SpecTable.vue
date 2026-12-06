<script setup lang="ts">
/** A plain specification table. Columns listed in `code` render as code. It scrolls sideways on a phone, so it is a focusable region. */
defineProps<{ head: string[]; rows: (string | number)[][]; code?: number[]; label?: string }>();
</script>

<template>
  <div class="sg-table-wrap" role="region" tabindex="0" :aria-label="label ?? head.join(', ')">
    <table class="sg-table">
      <thead><tr><th v-for="cell in head" :key="cell" scope="col">{{ cell }}</th></tr></thead>
      <tbody>
        <tr v-for="(row, r) in rows" :key="r">
          <td v-for="(cell, c) in row" :key="c"><code v-if="code?.includes(c)">{{ cell }}</code><template v-else>{{ cell }}</template></td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
