<script setup lang="ts">
/** One field of an action's form, or a nested object's fields together. */
import { computed, ref } from "vue";
import { entityTyped } from "./lib/entity-suggestions";
import { choicesOf, shown, type Entered, type EnteredValues, type Field } from "./lib/action-form";

export interface Suggestion { id: string; label: string }
const props = defineProps<{ field: Field; problems: Record<string, string>;
  /** Entities of these kinds that this reader may see and that match the text. */
  suggest: (kinds: string[], text: string) => Suggestion[] }>();
const entered = defineModel<EnteredValues>({ required: true });
const value = computed<Entered>({
  get: () => shown(props.field, entered.value),
  set: next => { entered.value = { ...entered.value, [props.field.key]: next }; },
});
const input = computed(() => props.field.input);
const problem = computed(() => props.problems[props.field.key]);
const hintId = computed(() => "action-hint-" + props.field.id);
const problemId = computed(() => "action-problem-" + props.field.id);
const titleId = computed(() => "action-title-" + props.field.id);
/** The server fills in the default of a field that is left empty. */
const fallback = computed(() => {
  const { default: given } = input.value;
  if (value.value !== "" || given == null || given === "" || typeof given === "object" && !Array.isArray(given)) return;
  const label = props.field.options?.find(option => option.value === given)?.label;
  return "Left empty, this uses “" + (label ?? [given].flat().join(", ")) + "”.";
});
const fallbackId = computed(() => "action-default-" + props.field.id);
const nameId = computed(() => "action-entity-" + props.field.id);
const listId = computed(() => "action-suggestions-" + props.field.id);
const placeholder = computed(() => input.value["x-seikika-placeholder"]);

const kinds = computed(() => (props.field.control === "lines" ? input.value.items : input.value)?.["x-seikika-entities"]);
/** An entity to add to a list, which holds one on each line. */
const adding = ref("");
const added = ref("");
const suggestions = computed(() => kinds.value ? props.suggest(kinds.value, props.field.control === "lines" ? adding.value : String(value.value)) : []);
const nameOf = (id: string) => suggestions.value.find(item => item.id === id && item.label !== id)?.label;
/** The page submits the id. The reader sees whose it is. */
const chosen = computed(() => props.field.control === "text" ? nameOf(String(value.value)) : undefined);
function add() {
  const id = entityTyped(suggestions.value, adding.value);
  if (!id) return;
  added.value = "Added " + (nameOf(id) ?? id) + ".";
  value.value = [...String(value.value).split("\n").filter(line => line.trim() && line.trim() !== id), id].join("\n");
  adding.value = "";
}

/** Someone who types a name and picks no suggestion means the entity of that name. */
function settle() {
  if (kinds.value) value.value = entityTyped(suggestions.value, String(value.value));
}
const hint = computed(() => {
  const { description } = input.value;
  const told = props.field.control !== "lines" || /\b(each|per|separate) line/i.test(description ?? "");
  return [description, !told && "Enter one on each line."].filter(Boolean).join(" ");
});

const described = computed(() => [hint.value ? hintId.value : "",
  chosen.value && nameId.value, fallback.value && fallbackId.value, problem.value && problemId.value].filter(Boolean).join(" ") || undefined);
const state = computed(() => ({ "aria-labelledby": titleId.value, "aria-invalid": problem.value ? true as const : undefined, "aria-describedby": described.value,
  "aria-required": props.field.required || undefined }));
</script>

<template>
  <fieldset v-if="field.control === 'group' || field.control === 'choices'" class="action-field-group" :data-control="field.control" :aria-describedby="described">
    <legend>{{ field.title }}<template v-if="field.required"> (required)</template></legend>
    <small v-if="input.description" :id="hintId" class="sub">{{ input.description }}</small>
    <template v-if="field.control === 'group'">
      <ActionField v-for="child in field.fields" :key="child.key" v-model="entered" :field="child" :problems="problems" :suggest="suggest" />
    </template>
    <template v-else>
      <label v-for="choice in choicesOf(input)" :key="String(choice.value)" class="action-choice">
        <input v-model="value" type="checkbox" :value="String(choice.value)" :aria-invalid="state['aria-invalid']" :aria-describedby="problem ? problemId : undefined" />
        {{ choice.label }}
      </label>
    </template>
    <span v-if="problem" :id="problemId" class="action-problem">{{ problem }}</span>
  </fieldset>
  <template v-else>
    <label class="report-field">
      <span :id="titleId">{{ field.title }}<template v-if="field.required"> (required)</template></span>
      <small v-if="hint" :id="hintId" class="sub">{{ hint }}</small>
      <select v-if="field.control === 'select'" v-model="value" v-bind="state">
        <option value="">{{ placeholder ?? "Select a value" }}</option>
        <option v-for="option in field.options" :key="String(option.value)" :value="String(option.value)">{{ option.label }}</option>
      </select>
      <select v-else-if="field.control === 'yes-no'" v-model="value" v-bind="state">
        <option value="">Not specified</option><option value="true">Yes</option><option value="false">No</option>
      </select>
      <input v-else-if="field.control === 'checkbox'" v-model="value" type="checkbox" v-bind="state" />
      <textarea v-else-if="['lines', 'json', 'textarea'].includes(field.control)" v-model="value as string" v-bind="state" rows="3"
        :placeholder="placeholder ?? (field.control === 'json' ? input.type === 'array' ? '[]' : '{}' : undefined)"></textarea>
      <input v-else-if="field.control === 'number'" v-model="value" v-bind="state" type="number" :step="input.type === 'integer' ? '1' : 'any'" :placeholder="placeholder" />
      <input v-else v-model="value" v-bind="state" type="text" :placeholder="placeholder" :list="kinds ? listId : undefined" :autocomplete="kinds ? 'off' : undefined" @change="settle" />
      <small v-if="fallback" :id="fallbackId" class="sub">{{ fallback }}</small>
      <small v-if="chosen" :id="nameId" class="sub">{{ chosen }}</small>
      <span v-if="problem" :id="problemId" class="action-problem">{{ problem }}</span>
    </label>
    <div v-if="kinds && field.control === 'lines'" class="action-add">
      <label class="report-field">Search to add to “{{ field.title }}”
        <input v-model="adding" type="text" :list="listId" autocomplete="off" @keydown.enter.prevent="add" />
      </label>
      <button type="button" class="sk-button" :disabled="!adding.trim()" @click="add">Add</button>
      <span class="sub" role="status">{{ added }}</span>
    </div>
    <datalist v-if="kinds" :id="listId"><option v-for="item in suggestions" :key="item.id" :value="item.id" :label="item.label === item.id ? undefined : item.label" /></datalist>
  </template>
</template>

<style scoped>
.action-field-group { margin: 0 0 1rem; padding: .75rem 1rem .5rem; max-width: 42rem; box-sizing: border-box; min-inline-size: 0; border: 1px solid var(--line-strong); border-radius: 8px; }
.action-field-group > legend { padding-inline: .35rem; margin-inline-start: -.35rem; }
.action-field-group > small { display: block; margin-block-end: .6rem; }
.action-field-group > .action-problem { display: block; margin-block: .35rem; color: var(--fail); font-weight: 600; }
.action-choice { display: flex; align-items: center; gap: .6rem; min-block-size: 36px; }
.action-choice input { flex: none; width: 1.5rem; height: 1.5rem; margin: 0; }
.action-add { display: flex; flex-wrap: wrap; align-items: end; gap: .35rem .75rem; max-width: 42rem; margin-block: -.35rem .85rem; }
.action-add .report-field { flex: 1 1 14rem; margin: 0; }
.action-add [role="status"] { flex-basis: 100%; }
</style>
