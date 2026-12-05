<!-- A version 2 page for GitHubApp: the host's sections in two columns, what the app may do first. -->
<script setup lang="ts">
defineOptions({ inheritAttrs: false });
defineProps<{ entityId: string; kind: string; sections: readonly string[] }>();
</script>

<template>
  <div class="app-page">
    <div class="main">
      <component :is="'slot'" name="what" />
      <component :is="'slot'" name="permissions" />
      <component :is="'slot'" name="good" />
      <component :is="'slot'" name="better" />
    </div>
    <div class="side">
      <component :is="'slot'" name="relate" />
      <component :is="'slot'" name="code" />
      <component :is="'slot'" name="act" />
    </div>
    <component :is="'slot'" name="fields" />
  </div>
</template>
