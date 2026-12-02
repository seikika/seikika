<script setup lang="ts">
import * as cascadeSelect from "@zag-js/cascade-select";
import { normalizeProps, useMachine } from "@zag-js/vue";
import { computed, onMounted, ref, Teleport, useId } from "vue";
import type { CascadeNode } from "./cascade-select";
import CascadeSelectLevel from "./CascadeSelectLevel.vue";

/**
 * Hierarchical select. Each column is the children of the highlighted branch.
 * Use it when the choice is a path, such as a table property and then a value.
 * Use a native select for a short flat list.
 */
interface Props {
  /** Accessible name. It stays visible while the list is open. */
  label: string;
  /** Text shown before a path is chosen. */
  placeholder?: string;
  /** Options. An empty list is the empty state. */
  nodes: CascadeNode[];
  /** Selected paths. Each path runs from the root to a leaf. */
  modelValue?: string[][];
  /** Keep the list open and allow more than one path. */
  multiple?: boolean;
  /** Ignore pointer and keyboard input. */
  disabled?: boolean;
  /** Mark the trigger invalid. */
  invalid?: boolean;
  /** Recovery text. Shown under the control and named from the trigger. */
  error?: string;
  /** Open on the first render. Stories use this for the empty list. */
  defaultOpen?: boolean;
  /** DOM id prefix. A generated id is used when this is omitted. */
  id?: string;
  /** Form field name. A hidden input carries the path. */
  name?: string;
}
const props = withDefaults(defineProps<Props>(), {
  placeholder: "Choose",
  modelValue: () => [],
  multiple: false,
  disabled: false,
  invalid: false,
  error: "",
  defaultOpen: false,
  id: "",
  name: "",
});
const emit = defineEmits<{
  /** The selected paths after a choice or a clear. */
  "update:modelValue": [value: string[][]];
}>();

const generatedId = useId();
const controlId = computed(() => props.id || generatedId);
const errorId = computed(() => controlId.value + "-error");
const rootEl = ref<HTMLElement | null>(null);
const portalTo = ref<HTMLElement | string>("body");
const collection = computed(() => cascadeSelect.collection<CascadeNode>({
  nodeToValue: node => node.value,
  nodeToString: node => node.label,
  nodeToChildren: node => node.children ?? [],
  isNodeDisabled: node => node.disabled === true,
  rootNode: { label: props.label, value: controlId.value + ":root", children: props.nodes },
}));
const service = useMachine(cascadeSelect.machine, computed(() => ({
  id: controlId.value,
  collection: collection.value,
  value: props.modelValue,
  multiple: props.multiple,
  disabled: props.disabled,
  invalid: props.invalid || Boolean(props.error),
  defaultOpen: props.defaultOpen,
  name: props.name || undefined,
  closeOnSelect: !props.multiple,
  loopFocus: true,
  positioning: { placement: "bottom-start" as const, gutter: 4, strategy: "fixed" as const, flip: true, slide: true, overflowPadding: 8 },
  onValueChange(details: { value: string[][] }) {
    emit("update:modelValue", details.value);
  },
})));
const api = computed(() => cascadeSelect.connect(service, normalizeProps));
const contentProps = computed(() => {
  const attrs = { ...api.value.getContentProps() };
  // An empty highlight points at an id that is not an option.
  if (!api.value.highlightedValue.length) delete attrs["aria-activedescendant"];
  return attrs;
});
const empty = computed(() => props.nodes.length === 0);
const rootNode = computed(() => collection.value.rootNode);
onMounted(() => {
  const theme = rootEl.value?.closest(".seikika-ui");
  portalTo.value = theme instanceof HTMLElement ? theme : "body";
});
</script>

<template>
  <div ref="rootEl" v-bind="api.getRootProps()" class="sk-cascade">
    <label v-bind="api.getLabelProps()">{{ label }}</label>
    <div v-bind="api.getControlProps()">
      <button v-bind="api.getTriggerProps()" :aria-describedby="error ? errorId : undefined">
        <span v-bind="api.getValueTextProps()">{{ api.valueAsString || placeholder }}</span>
        <span v-bind="api.getIndicatorProps()" aria-hidden="true">{{ api.open ? "▴" : "▾" }}</span>
      </button>
      <button v-bind="api.getClearTriggerProps()">Clear</button>
      <input v-bind="api.getHiddenInputProps()" />
    </div>
    <p v-if="error" :id="errorId" class="sk-error">{{ error }}</p>
    <Teleport :to="portalTo">
      <div v-bind="api.getPositionerProps()" class="sk-cascade-positioner">
        <p v-if="empty" v-show="api.open" class="sk-cascade-empty" role="status">No options.</p>
        <div v-else v-bind="contentProps">
          <CascadeSelectLevel :node="rootNode" :api="api" :collection="collection" :index-path="[]" :value="[]" />
        </div>
      </div>
    </Teleport>
  </div>
</template>
