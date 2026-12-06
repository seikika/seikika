import { h } from "vue";
import PageFrame from "@seikika/ui/components/PageFrame.vue";
import type { CascadeNode } from "@seikika/ui/cascade-select";
import CascadeSelectDemo from "./CascadeSelectDemo.vue";
import CascadeFilterGrid from "./CascadeFilterGrid.vue";

// Component tokens alias semantic colors. The hexes are the light and dark values of those colors.
const cascadeTokens = `--cascade-surface: var(--color-card) /* light #ffffff dark #1d1d1b */
--cascade-text: var(--color-fg) /* light #1d1d1b dark #ecebe7 */
--cascade-muted: var(--color-muted) /* light #5f5f5a dark #b0afa8 */
--cascade-border: var(--color-line) /* light #e4e2dc dark #2f2f2c */
--cascade-highlight: var(--color-accent-bg) /* light #e8eff6 dark #1e2a36 */
--cascade-selected: var(--color-accent) /* light #2f5d8a dark #8fbbe6 */
--cascade-danger: var(--color-danger) /* light #b23a2f dark #f08a80 */`;

const places: CascadeNode[] = [
  {
    label: "North America",
    value: "north-america",
    children: [
      { label: "Canada", value: "canada", children: [{ label: "Ontario", value: "ontario", children: [{ label: "Toronto", value: "toronto" }] }] },
      { label: "Mexico", value: "mexico" },
    ],
  },
  { label: "Kenya", value: "kenya", children: [{ label: "Nairobi", value: "nairobi" }] },
];

const keyboardPlaces: CascadeNode[] = [
  { label: "North America", value: "north-america", children: [{ label: "Canada", value: "canada" }, { label: "Mexico", value: "mexico" }] },
];

const statuses: CascadeNode[] = [
  { label: "Open", value: "open" },
  { label: "Closed", value: "closed", disabled: true },
  { label: "Archived", value: "archived", disabled: true, children: [{ label: "2019", value: "2019" }] },
  { label: "Draft", value: "draft" },
];

interface DemoProps {
  label: string;
  nodes: CascadeNode[];
  placeholder?: string;
  disabled?: boolean;
  invalid?: boolean;
  error?: string;
  defaultOpen?: boolean;
}

function demo(title: string, description: string, props: DemoProps) {
  return {
    name: title,
    render: () => ({
      setup: () => () => h(PageFrame, {}, {
        default: () => [
          h("h1", { class: "sk-title" }, title),
          h("p", { class: "sk-body" }, description),
          h(CascadeSelectDemo, props),
          h("p", { class: "sk-code sk-token-list" }, cascadeTokens),
        ],
      }),
    }),
  };
}

export default {
  title: "Design system/Components/Cascade select",
  parameters: {
    docs: {
      description: {
        component: "Use this for a path of choices, such as a table property and then a value. Use a native select for a short flat list. Arrow keys move inside a column. Arrow right opens the next column. Arrow left returns. Enter selects a leaf. Escape closes.",
      },
    },
  },
};

/** No options. The list says so, and the trigger stays empty. */
export const Empty = demo("Empty", "There is nothing to choose. The list says that instead of closing with no explanation.", {
  label: "Filter by",
  placeholder: "Choose a property",
  nodes: [],
  defaultOpen: true,
});

/** A single column. A native select is the usual control for this shape. */
export const OneLevel = demo("One level", "One column is a flat list. Kind, scope, and grouping stay native selects. This story shows the cascade select still works when a caller has only one level.", {
  label: "Kind",
  placeholder: "All kinds",
  nodes: [
    { label: "Service", value: "service" },
    { label: "Team", value: "team" },
    { label: "Repository", value: "repository" },
  ],
});

/** Four levels, so a third and fourth column open from the highlighted branch. */
export const Deep = demo("Deep cascade", "North America, Canada, Ontario, then Toronto. Each highlighted branch opens the next column. A leaf selects the whole path.", {
  label: "Place",
  placeholder: "Choose a place",
  nodes: places,
});

/** Arrow down opens, arrow right enters the next column, Enter selects Canada. */
export const Keyboard = demo("Keyboard", "Focus the Location control. Arrow down opens it. Arrow right enters North America. Enter selects Canada. Escape closes the list and returns focus to the control.", {
  label: "Location",
  placeholder: "Choose a place",
  nodes: keyboardPlaces,
});

/** Closed and Archived stay visible and cannot be chosen. */
export const DisabledOptions = demo("Disabled options", "Closed and Archived are visible and skipped. Open and Draft can be chosen. A disabled branch does not open its children.", {
  label: "Status",
  placeholder: "Choose a status",
  nodes: statuses,
  defaultOpen: true,
});

/** The field error names the missing choice and how to fix it. */
export const Invalid = demo("Invalid", "The trigger uses the danger border. The message says what to choose. It is not a permission error.", {
  label: "Filter by",
  placeholder: "Choose a property",
  error: "Choose a property, then a value.",
  nodes: [
    { label: "Owner", value: "owner", children: [{ label: "Payments", value: "payments" }] },
  ],
});

/** The catalog grid's property filter: one property, then one value, shown as a chip. */
export const TableFilter = {
  name: "Table filter",
  render: () => ({
    setup: () => () => h(PageFrame, {}, {
      default: () => [
        h("h1", { class: "sk-title" }, "Table filter"),
        h("p", { class: "sk-body" }, "Choose Owner, then Payments. The data grid keeps the matching services. Remove the chip to widen the list again. Kind in the grid's own toolbar is a separate flat control."),
        h(CascadeFilterGrid),
        h("p", { class: "sk-code sk-token-list" }, cascadeTokens),
      ],
    }),
  }),
};
