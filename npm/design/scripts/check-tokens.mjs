// The CSS sheet and the Storybook source must carry the same hex values as the DTCG files.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

const pkg = join(dirname(fileURLToPath(import.meta.url)), "..");
const repo = join(pkg, "../..");
const light = JSON.parse(readFileSync(join(pkg, "tokens/seikika.tokens.json"), "utf8"));
const dark = JSON.parse(readFileSync(join(pkg, "tokens/seikika.dark.tokens.json"), "utf8"));
const resolver = JSON.parse(readFileSync(join(pkg, "tokens/seikika.resolver.json"), "utf8"));
const css = readFileSync(join(repo, "npm/ui-kit/src/tokens.css"), "utf8");
const theme = readFileSync(join(repo, "npm/ui-kit/src/theme.css"), "utf8");
const home = readFileSync(join(repo, "npm/site/src/styles/homepage.css"), "utf8");
const story = readFileSync(join(repo, "npm/report-ui/stories/design-kit.stories.ts"), "utf8");
const cascadeStory = readFileSync(join(repo, "npm/report-ui/stories/cascade-select.stories.ts"), "utf8");

function hexes(group) {
  return Object.values(group).map(token => token.$value.hex);
}

const lightHex = hexes(light.color);
const darkHex = hexes(dark.color);
assert.deepEqual(Object.keys(dark.color), Object.keys(light.color));
for (const hex of [...lightHex, ...darkHex]) {
  assert.ok(css.includes(hex), "tokens.css missing " + hex);
  assert.ok(story.includes(hex), "design-kit story missing " + hex);
}

const aliases = [
  "--bg: var(--color-bg)",
  "--fg: var(--color-fg)",
  "--muted: var(--color-muted)",
  "--line: var(--color-line)",
  "--card: var(--color-card)",
  "--tint: var(--color-tint)",
  "--accent: var(--color-accent)",
  "--accent-bg: var(--color-accent-bg)",
  "--pass: var(--color-success)",
  "--fail: var(--color-danger)",
  "--unknown: var(--color-warning)",
];
for (const line of aliases) assert.ok(theme.includes(line), "theme.css missing " + line);
assert.equal(theme.includes("#2f5d8a"), false);
assert.ok(home.includes("--accent: var(--color-accent)"));
assert.equal(home.includes("#b93825"), false);
assert.ok(css.includes('--brand-mark: url("/brand/mark.svg")'));
assert.ok(story.includes('--brand-mark: url("/brand/mark.svg")'));
assert.ok(story.includes("url(\"/brand/mark-mono.svg\")"));
assert.deepEqual(resolver.modifiers.colorScheme.contexts.dark, [{ "$ref": "seikika.dark.tokens.json" }]);
assert.equal(resolver.modifiers.motion.contexts.reduce[0].motion.duration.fast.$value.value, 0);
assert.equal(light.motion.reduced.$value.value, 0);
assert.equal(light.color.accent.$value.hex, "#2f5d8a");
const cascadeAliases = {
  surface: "{color.card}",
  text: "{color.fg}",
  muted: "{color.muted}",
  border: "{color.line}",
  highlight: "{color.accent-bg}",
  selected: "{color.accent}",
  danger: "{color.danger}",
};
for (const [name, alias] of Object.entries(cascadeAliases)) {
  assert.equal(light.component["cascade-select"][name].$value, alias);
  const variable = "--cascade-" + name + ": var(--" + alias.slice(1, -1).replaceAll(".", "-") + ")";
  assert.ok(css.includes(variable), "tokens.css missing " + variable);
  assert.ok(cascadeStory.includes("--cascade-" + name), "cascade story missing --cascade-" + name);
}
console.log("design tokens match the CSS aliases and the Storybook source");
