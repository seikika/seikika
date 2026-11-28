<script setup>
defineProps({ iso: String, label: String, lang: String });
</script>

<template><time :datetime="iso" :lang="lang">{{ label }}</time></template>
