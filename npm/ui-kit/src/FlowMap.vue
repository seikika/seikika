<script setup lang="ts">
import { computed } from "vue";
import { flowLayout, flowSentences, type FlowEdge, type FlowNode } from "./flow-map";

/**
 * Boxes and labelled arrows that show who asks whom, and for what. It runs left to right, and top to bottom
 * in a narrow container. The drawing is hidden from assistive technology, which reads the same nodes and
 * arrows as a list. For entities and their relations from a catalog, use RelationGraph.
 */
interface Props {
  /** The places, each with its position. */
  nodes: FlowNode[];
  /** The movements between them. */
  edges: FlowEdge[];
  /** What the drawing shows, for its accessible name. */
  label: string;
}
const props = defineProps<Props>();
const views = computed(() => (["wide", "tall"] as const).map(direction => ({ direction, ...flowLayout(props.nodes, props.edges, direction) })));
const sentences = computed(() => flowSentences(props.nodes, props.edges));
</script>

<template>
  <div class="sk-flow" role="group" :aria-label="label">
    <div v-for="view in views" :key="view.direction" class="sk-flow-view" :data-direction="view.direction"
      :style="{ '--tracks': view.tracks }" aria-hidden="true">
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" focusable="false">
        <polyline v-for="line in view.lines" :key="line.edge.from + line.edge.to" :data-idle="line.edge.idle || undefined"
          :points="line.points.map(p => p.join(',')).join(' ')" vector-effect="non-scaling-stroke" />
      </svg>
      <span v-for="box in view.boxes" :key="box.node.id" class="sk-flow-node" :data-state="box.node.state ?? 'active'"
        :style="{ left: box.x + '%', top: box.y + '%', width: box.width + '%', height: box.height + '%' }">
        <strong>{{ box.node.label }}</strong>
        <span v-if="box.node.detail">{{ box.node.detail }}</span>
      </span>
      <template v-for="line in view.lines" :key="line.edge.from + line.edge.to">
        <i v-if="!line.edge.idle" class="sk-flow-head" :data-heading="line.heading"
          :style="{ left: line.points.at(-1)![0] + '%', top: line.points.at(-1)![1] + '%' }"></i>
        <span v-if="!line.edge.idle" class="sk-flow-label" :style="{ left: line.label[0] + '%', top: line.label[1] + '%' }">{{ line.edge.label }}</span>
      </template>
    </div>
    <ul class="sk-sr">
      <li v-for="node in nodes.filter(n => n.detail)" :key="node.id">{{ node.label }}: {{ node.detail }}</li>
      <li v-for="sentence in sentences" :key="sentence">{{ sentence }}</li>
    </ul>
  </div>
</template>
