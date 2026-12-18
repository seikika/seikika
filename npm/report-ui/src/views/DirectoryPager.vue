<script setup lang="ts">
defineProps<{ pager: { page: number; pages: number }; change: (params: Record<string,string>) => string }>();
</script>

<template>
  <nav v-if="pager.pages > 1" class="fd-pager" aria-label="Results pages">
    <a v-if="pager.page > 1" :href="change({page:String(pager.page-1)})">← Previous</a>
    <span>Page {{ pager.page }} of {{ pager.pages }}</span>
    <a v-if="pager.page < pager.pages" :href="change({page:String(pager.page+1)})">Next →</a>
  </nav>
</template>
