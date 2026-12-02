import { h } from "vue";
import PageFrame from "@seikika/ui/components/PageFrame.vue";
import PageHeader from "@seikika/ui/components/PageHeader.vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { ROLE } from "@seikika/ui/standard-role";

// Token values are written here so a reader of this file sees them.
// They are the same hexes as npm/design/tokens/seikika.tokens.json and seikika.dark.tokens.json.
const tokens = `color.bg light #f7f6f2 dark #141413
color.fg light #1d1d1b dark #ecebe7
color.muted light #5f5f5a dark #b0afa8
color.line light #e4e2dc dark #2f2f2c
color.card light #ffffff dark #1d1d1b
color.tint light #f1efe9 dark #252523
color.accent light #2f5d8a dark #8fbbe6
color.accent-bg light #e8eff6 dark #1e2a36
color.success light #21683e dark #6fc493
color.danger light #b23a2f dark #f08a80
color.warning light #7a6420 dark #d6c177
font.body system-ui, -apple-system, Segoe UI, sans-serif
font.code ui-monospace, SFMono-Regular, Menlo, monospace
font.size.body 15px
font.size.label 13px
font.size.title 28px
font.line-height.body 1.55
space.1 4px
space.2 8px
space.3 12px
space.4 16px
space.5 24px
radius.section 12px
motion.duration.fast 120ms
motion.easing.standard cubic-bezier(0.2, 0, 0, 1)
motion.reduced 0ms
--brand-mark: url("/brand/mark.svg")
--brand-wordmark: "Seikika"`;

const swatches = [
  ["Canvas", "var(--color-bg)"],
  ["Text", "var(--color-fg)"],
  ["Accent", "var(--color-accent)"],
  ["Accent surface", "var(--color-accent-bg)"],
  ["Success", "var(--color-success)"],
  ["Danger", "var(--color-danger)"],
  ["Warning", "var(--color-warning)"],
];

function frame(title: string, description: string, body: ReturnType<typeof h>[]) {
  return h(PageFrame, {}, {
    default: () => [
      h(PageHeader, { title, description }),
      ...body,
    ],
  });
}

export default {
  title: "Design system/Kit",
  parameters: {
    docs: {
      description: {
        component: "Use these tokens for color, type, motion, and the logo. Use a field error when the person can fix the input. Use a note for an empty result or a permission limit. Add a Zag machine only for a dialog, menu, or listbox.",
      },
    },
  },
};

export const Colors = {
  name: "Colors",
  render: () => ({
    setup: () => () => frame("Colors", "One accent. Status colors stay separate. The list is the light and dark hex from the token files.", [
      h("ul", { style: "display: grid; gap: 8px; padding: 0; list-style: none" }, swatches.map(([name, fill]) => h("li", { style: "display: flex; align-items: center; gap: 8px" }, [
        h("span", { class: "sk-swatch", style: { background: fill }, "aria-hidden": "true" }),
        h("span", name),
      ]))),
      h("p", { class: "sk-code sk-token-list" }, tokens),
    ]),
  }),
};

export const Type = {
  name: "Type",
  render: () => ({
    setup: () => () => frame("Type", "Roles are title, body, label, and code. Numbers in a score use tabular figures.", [
      h("p", { class: "sk-title" }, "Page title, 28px"),
      h("p", { class: "sk-body" }, "Body, 15px on 1.55. Save a baseline in Git, then compare the next change."),
      h("p", { class: "sk-label" }, "Label, 13px"),
      h("p", { class: "sk-code" }, "scorecard:maintainer-repo"),
      h("p", { class: "sk-nums" }, "1280 findings, 12 failing"),
    ]),
  }),
};

export const Motion = {
  name: "Motion",
  render: () => ({
    setup: () => () => frame("Motion", "Fast motion is 120ms with cubic-bezier(0.2, 0, 0, 1). Reduced motion sets that duration to 0ms.", [
      h("p", { class: "sk-body" }, "motion.duration.fast is 120ms. motion.reduced is 0ms. Hover the sample. It moves only when the reader has not asked for reduced motion."),
      h("a", {
        href: "#motion-sample",
        id: "motion-sample",
        style: "display: inline-block; padding: 12px 16px; border: 1px solid var(--color-line); border-radius: var(--radius-section); color: var(--color-fg); text-decoration: none; transition: transform var(--motion-duration-fast) var(--motion-easing-standard)",
        onMouseenter: (event: MouseEvent) => { (event.currentTarget as HTMLElement).style.transform = "translateY(-2px)"; },
        onMouseleave: (event: MouseEvent) => { (event.currentTarget as HTMLElement).style.transform = "none"; },
      }, "Sample motion"),
    ]),
  }),
};

export const Errors = {
  name: "Errors and empty states",
  render: () => ({
    setup: () => () => frame("Errors", "A field error names the field and the fix. An empty result and a permission limit are not field errors.", [
      h("p", { class: "sk-label", id: "baseline-label" }, "Baseline path"),
      h("div", { class: "sk-field" }, [
        h("input", {
          id: "baseline-path",
          "aria-invalid": "true",
          "aria-describedby": "baseline-error",
          "aria-labelledby": "baseline-label",
          value: "",
        }),
      ]),
      h("p", { class: "sk-error", id: "baseline-error" }, "Enter a baseline path. Save the findings file in Git, then try again."),
      h("p", { class: "sk-note" }, "No findings yet. Save a baseline in Git to start the comparison."),
      h("p", { class: "sk-note", role: "status" }, "This report is restricted. Ask a portal operator for access."),
      h("button", { class: "sk-button", type: "button" }, "Save a baseline"),
    ]),
  }),
};

export const Logo = {
  name: "Logo",
  render: () => ({
    setup: () => () => frame("Logo", "The mark is --brand-mark. Changing it rebrands the logo without editing the page.", [
      h("p", { class: "sk-body" }, 'Default --brand-mark: url("/brand/mark.svg"). The wordmark is Seikika.'),
      h("p", { style: "display: flex; align-items: center; gap: 8px" }, [
        h("span", { class: "sk-mark", "aria-hidden": "true" }),
        h("span", "Seikika"),
      ]),
      h("p", { class: "sk-label" }, 'Rebrand preview, same page, next mark: url("/brand/mark-mono.svg")'),
      h("p", { style: "display: flex; align-items: center; gap: 8px" }, [
        h("span", { class: "sk-mark", style: '--brand-mark: url("/brand/mark-mono.svg")', "aria-hidden": "true" }),
        h("span", "Seikika"),
      ]),
    ]),
  }),
};

export const Roles = {
  name: "Standards and meta-standards",
  parameters: {
    docs: {
      description: {
        story: "Use RoleMark when a list or a page shows a scorecard or a rule. Standard rates the work. Meta-standard rates the standard. Gold on a meta-standard means well-formed. The chips use the card, tint, line, and muted text. They do not add a color. Leave comparisons unmarked.",
      },
    },
  },
  render: () => ({
    setup: () => () => frame("Standards and meta-standards", "The word is the cue. The icon repeats it. The medal color stays the level.", [
      h("div", { class: "sk-role-key" }, [
        h("p", {}, [h(RoleMark, { role: "standard" }), h("span", ROLE.standard.detail)]),
        h("p", {}, [h(RoleMark, { role: "meta" }), h("span", ROLE.meta.detail)]),
      ]),
    ]),
  }),
};

export const Layers = {
  name: "Adding a component",
  render: () => ({
    setup: () => () => frame("Adding a component", "New visual elements go in @seikika/ui tokens.css. Pages stay in @seikika/ui and the apps.", [
      h("ol", [
        h("li", "Add a token in the DTCG file and in tokens.css when the decision is a new color, size, or duration."),
        h("li", "Style the element with those variables. Write the values in a story in this folder."),
        h("li", "Put page composition in @seikika/ui, the portal, the report, or the site."),
        h("li", "Use Zag.js for a dialog, menu, or listbox. The cascade select is the listbox for a path of choices."),
      ]),
    ]),
  }),
};
