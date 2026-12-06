// The DTCG files are the source of every visual value. This check keeps the CSS, the brand and
// the consumers honest:
//   1. the generated block in @seikika/ui tokens.css matches the JSON (build-tokens --check);
//   2. light and dark carry the same semantic color names, and every hex matches its components;
//   3. text colors meet WCAG AA on the surfaces they sit on, in both schemes;
//   4. the Calibration brand values hold and no consumer hard-codes them;
//   5. the themed root, the cascade select and the resolver point at the right tokens.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { render } from "./build-tokens.mjs";

const pkg = join(dirname(fileURLToPath(import.meta.url)), "..");
const repo = join(pkg, "../..");
const json = name => JSON.parse(readFileSync(join(pkg, "tokens", name), "utf8"));
const text = path => readFileSync(join(repo, path), "utf8");
const light = json("seikika.tokens.json");
const dark = json("seikika.dark.tokens.json");
const resolver = json("seikika.resolver.json");
const css = text("npm/ui-kit/src/tokens.css");
const theme = text("npm/ui-kit/src/theme.css");
const components = text("npm/ui-kit/src/components.css");
const home = text("npm/site/src/styles/homepage.css");
const docs = text("npm/site/src/styles/brand.css");
const federation = text("npm/site/src/styles/federation.css");
const cascadeStory = text("npm/report-ui/stories/cascade-select.stories.ts");

// 1. Generated block.
const start = css.indexOf("/* tokens:start");
const end = css.indexOf("/* tokens:end */") + "/* tokens:end */".length;
assert.ok(start >= 0 && end > start, "tokens.css has no generated block");
assert.equal(css.slice(start, end), render(), "tokens.css is stale. Run: node npm/design/scripts/build-tokens.mjs");

// 2. Names and hexes.
assert.deepEqual(Object.keys(dark.color).filter(k => !k.startsWith("$")), Object.keys(light.color).filter(k => !k.startsWith("$")),
  "light and dark must name the same semantic colors");
function* colors(group, path = []) {
  for (const [key, node] of Object.entries(group)) {
    if (key.startsWith("$") || !node || typeof node !== "object") continue;
    if (node.$type === "color" && typeof node.$value === "object") yield [[...path, key].join("."), node.$value];
    else yield* colors(node, [...path, key]);
  }
}
for (const [name, value] of [...colors(light), ...colors(dark)]) {
  assert.match(value.hex, /^#[0-9a-f]{6}$/, name + " hex must be lowercase #rrggbb");
  const fromHex = [1, 3, 5].map(i => parseInt(value.hex.slice(i, i + 2), 16) / 255);
  value.components.forEach((c, i) => assert.ok(Math.abs(c - fromHex[i]) < 0.003, `${name} components disagree with ${value.hex}`));
}

// 3. Contrast.
const lum = hex => {
  const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255).map(c => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
export const contrast = (a, b) => {
  const [x, y] = [lum(a), lum(b)].sort((m, n) => n - m);
  return (x + 0.05) / (y + 0.05);
};
const mix = (a, b, t) => "#" + [1, 3, 5].map(i => Math.round(parseInt(a.slice(i, i + 2), 16) * t + parseInt(b.slice(i, i + 2), 16) * (1 - t)).toString(16).padStart(2, "0")).join("");
const TEXT = ["fg", "muted", "subtle", "accent", "accent-strong", "success", "danger", "warning", "judged"];
const SURFACES = ["bg", "card", "tint"];
for (const [scheme, doc] of [["light", light], ["dark", dark]]) {
  const hex = name => doc.color[name].$value.hex;
  for (const fg of TEXT) for (const bg of SURFACES) {
    const ratio = contrast(hex(fg), hex(bg));
    assert.ok(ratio >= 4.5, `${scheme}: color.${fg} on color.${bg} is ${ratio.toFixed(2)}:1, below AA 4.5:1`);
  }
  for (const tone of ["success", "danger", "warning", "judged", "accent", "brand"]) {
    const ratio = contrast(hex(tone), hex(tone + "-bg"));
    assert.ok(ratio >= 4.5, `${scheme}: color.${tone} on color.${tone}-bg is ${ratio.toFixed(2)}:1`);
  }
  assert.ok(contrast(hex("on-ink"), hex("ink")) >= 7, `${scheme}: text on the ink bar must reach AAA`);
  assert.ok(contrast(hex("line-strong"), hex("bg")) >= 3, `${scheme}: field borders need 3:1 against the canvas`);
  assert.ok(contrast(hex("focus"), hex("bg")) >= 3, `${scheme}: the focus ring needs 3:1 against the canvas`);
  for (const medal of ["none", "bronze", "silver", "gold", "skipped"]) {
    const ink = doc.color.medal[medal + "-ink"].$value.hex;
    // A level pill is the ink on an 18% wash of the medal fill, and it sits on card or tint.
    const fill = doc.color.medal[medal].$value.hex;
    for (const surface of ["card", "tint"]) {
      const pill = mix(fill, hex(surface), 0.18);
      for (const [name, bg] of [[surface, hex(surface)], [surface + " pill", pill]]) {
        const ratio = contrast(ink, bg);
        assert.ok(ratio >= 4.5, `${scheme}: medal ${medal}-ink on ${name} is ${ratio.toFixed(2)}:1`);
      }
    }
  }
}

// 4. Brand. These four values are the Calibration brand (docs/design/homepage-brand.md).
assert.equal(light.color.fg.$value.hex, "#1e211e", "brand ink");
assert.equal(light.color.bg.$value.hex, "#f5f2e9", "brand paper");
assert.equal(light.color.brand.$value.hex, "#b93825", "brand vermilion");
assert.equal(light.palette.neutral["300"].$value.hex, "#cbc7ba", "brand rule");
for (const [path, source] of [["homepage.css", home], ["brand.css", docs], ["federation.css", federation], ["theme.css", theme], ["components.css", components]])
  assert.equal(/#[0-9a-f]{6}\b/i.test(source.replace(/\/\*[\s\S]*?\*\//g, "")), false, path + " must use tokens, not hex values");
assert.ok(docs.includes('@import "@seikika/ui/tokens.css"'), "the docs theme must import the tokens");
assert.ok(css.includes('--brand-mark: url("/brand/mark.svg")'));

// 5. Aliases.
const aliases = {
  "--bg": "--color-bg", "--fg": "--color-fg", "--muted": "--color-muted", "--line": "--color-line",
  "--card": "--color-card", "--tint": "--color-tint", "--accent": "--color-accent", "--accent-bg": "--color-accent-bg",
  "--brand": "--color-brand", "--pass": "--color-success", "--fail": "--color-danger", "--unknown": "--color-warning",
};
for (const [short, token] of Object.entries(aliases)) assert.ok(theme.includes(`${short}: var(${token})`), `theme.css must alias ${short} to ${token}`);
for (const [name, token] of Object.entries(light.component["cascade-select"])) {
  if (name.startsWith("$")) continue;
  const variable = "--cascade-" + name + ": var(--" + token.$value.slice(1, -1).replaceAll(".", "-") + ")";
  assert.ok(css.includes(variable), "tokens.css missing " + variable);
  assert.ok(cascadeStory.includes("--cascade-" + name), "cascade story missing --cascade-" + name);
}
assert.deepEqual(resolver.modifiers.colorScheme.contexts.dark, [{ "$ref": "seikika.dark.tokens.json" }]);
assert.equal(resolver.modifiers.motion.contexts.reduce[0].motion.duration.fast.$value.value, 0);
assert.equal(light.motion.reduced.$value.value, 0);

console.log("design tokens: generated CSS current, AA contrast in both schemes, brand values held, consumers on tokens");
