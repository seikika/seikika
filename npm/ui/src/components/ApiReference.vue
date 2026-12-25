<script setup lang="ts">
import { computed } from "vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import DocumentNodes, { documentHref } from "../document-nodes";
import type { Json } from "../api";
import SchemaView from "./SchemaView.vue";

/** An API definition: its operations by tag, or one operation in full. */
const props = defineProps<{ entity: string; page: string; api?: Json; operation?: Json }>();
interface Operation { key: string; method: string; path: string; summary: string; tags: string[]; deprecated: boolean }
const groups = computed(() => {
  const byTag = new Map<string, Operation[]>();
  for (const operation of (props.api?.operations ?? []) as Operation[]) {
    for (const tag of operation.tags.length ? operation.tags : ["Operations"]) {
      if (!byTag.has(tag)) byTag.set(tag, []);
      byTag.get(tag)!.push(operation);
    }
  }
  return [...byTag];
});
</script>

<template>
  <div v-if="operation" class="api-operation">
    <p><a :href="documentHref(entity, page)">All operations</a></p>
    <h3><code class="api-method" :data-method="operation.method">{{ operation.method }}</code> <code>{{ operation.path }}</code></h3>
    <p v-if="operation.deprecated"><strong>Deprecated.</strong></p>
    <p v-if="operation.summary">{{ operation.summary }}</p>
    <DocumentNodes :nodes="operation.description" />
    <p v-if="operation.security.length" class="sub">Sign-in: {{ operation.security.join(" or ") }}</p>
    <SectionCard v-if="operation.parameters.length" title="Parameters" heading="h4">
      <ul class="api-fields">
        <li v-for="parameter in operation.parameters" :key="parameter.in + parameter.name">
          <SchemaView :schema="parameter.schema" :label="parameter.name + (parameter.required ? ' (required)' : '')" />
          <p class="sub">In {{ parameter.in }}<template v-if="parameter.deprecated"> · deprecated</template></p>
          <DocumentNodes :nodes="parameter.description" />
        </li>
      </ul>
    </SectionCard>
    <SectionCard v-if="operation.requestBody" :title="operation.requestBody.required ? 'Request body (required)' : 'Request body'" heading="h4">
      <DocumentNodes :nodes="operation.requestBody.description" />
      <template v-for="body in operation.requestBody.content" :key="body.type">
        <p class="sub">{{ body.type }}</p>
        <SchemaView :schema="body.schema" />
        <pre v-if="body.example" tabindex="0"><code>{{ body.example }}</code></pre>
      </template>
    </SectionCard>
    <SectionCard title="Responses" heading="h4">
      <div v-for="response in operation.responses" :key="response.status">
        <h5>{{ response.status }}</h5>
        <DocumentNodes :nodes="response.description" />
        <template v-for="body in response.content" :key="body.type">
          <p class="sub">{{ body.type }}</p>
          <SchemaView v-if="body.schema" :schema="body.schema" />
          <pre v-if="body.example" tabindex="0"><code>{{ body.example }}</code></pre>
        </template>
      </div>
    </SectionCard>
  </div>
  <div v-else-if="api">
    <p class="sub">OpenAPI {{ api.spec }}<template v-if="api.version"> · version {{ api.version }}</template><template v-if="api.servers.length"> · {{ api.servers.join(", ") }}</template></p>
    <DocumentNodes :nodes="api.description" />
    <p v-if="!groups.length" class="sub">This definition lists no operations.</p>
    <SectionCard v-for="[tag, operations] in groups" :key="tag" :title="tag" heading="h3">
      <ul class="api-operations">
        <li v-for="item in operations" :key="item.key">
          <a :href="documentHref(entity, page, item.key)"><code class="api-method" :data-method="item.method">{{ item.method }}</code> <code>{{ item.path }}</code></a>
{{ " " }}<span v-if="item.summary">{{ item.summary }}</span>{{ " " }}<span v-if="item.deprecated" class="sub">Deprecated</span>
        </li>
      </ul>
    </SectionCard>
  </div>
</template>
