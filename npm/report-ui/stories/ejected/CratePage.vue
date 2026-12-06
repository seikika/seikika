<!--
  The Crate page, ejected by `seikika display eject Crate` from the guide page spec.
  Each native slot is one section of that page, drawn by the host as the YAML draws it. Move slots,
  wrap them in your own elements and add components between them, but keep every one: to leave a
  section out, hide it in the kind's display keys. Register it as a version 2 page, with a
  Vue mount adapter such as vueComponent in examples/catalog-ui-extensions/src/adapters.mjs:

    { apiVersion: 2, id: "acme/crate-page", target: "page", kind: "Crate", mount: vueComponent(Page) }

  The host checks for one slot per section of the kind's page and falls back to the standard page
  otherwise: when the page spec gains a section, eject again or add its slot.
-->
<script setup lang="ts">
defineOptions({ inheritAttrs: false });
defineProps<{ entityId: string; kind: string; sections: readonly string[] }>();
</script>

<template>
  <div class="seikika-page">
    <component :is="'slot'" name="what" /> <!-- What does this crate do? -->
    <component :is="'slot'" name="good" /> <!-- How good is it? -->
    <component :is="'slot'" name="better" /> <!-- How do I get it to good? -->
    <component :is="'slot'" name="hotspots" /> <!-- Where is the code hardest to change? -->
    <component :is="'slot'" name="relate" /> <!-- What does it build on, and what uses it? -->
    <component :is="'slot'" name="code" /> <!-- Where does it live? -->
    <component :is="'slot'" name="act" /> <!-- What can I do with it? -->
    <component :is="'slot'" name="fields" /> <!-- Every field -->
  </div>
</template>
