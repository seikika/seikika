<template>
  <div class="summary-grid">
    <component :is="'slot'" name="context" /><component :is="'slot'" name="actions" />
  </div>
  <div class="detail-grid">
    <component :is="'slot'" name="facts" /><component :is="'slot'" name="scores" />
  </div>
</template>
