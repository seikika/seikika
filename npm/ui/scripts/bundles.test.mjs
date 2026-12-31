import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { allExtensions, pageQuery } from "../src/bundles.ts";

const built = [{ id: "acme/built" }];
const at = name => `/ui/bundles/${name}/0a1b/main.js`;

test("a portal without bundles keeps what was compiled in", () => {
  assert.equal(allExtensions(built, [""]), built);
  assert.equal(allExtensions(undefined, []), undefined);
});

test("one module that fails leaves the others and the compiled ones", async t => {
  const said = t.mock.method(console, "warn", () => {});
  const load = async address => {
    if (address === at("broken")) throw new SyntaxError("Unexpected token");
    return { default: address === at("odd") ? {} : [{ id: address }] };
  };
  const all = await allExtensions(async () => built, ["broken", "odd", "good"].map(at), load)();
  assert.deepEqual(all.map(e => e.id), ["acme/built", at("good")]);
  assert.equal(said.mock.callCount(), 2);
});

test("only the portal's own address for bundles is loaded as code", () => {
  for (const address of ["https://evil.example/ui/bundles/a/0a/x.js", "//evil.example/x.js", "/ui/bundles/a/0a/x.js?y", "/ui/bundles/a/0a/../../../../x/notes/x.js", "/v1/x.js", "data:text/javascript,1"]) {
    assert.equal(allExtensions(undefined, [address]), undefined, address);
  }
});

test("a page reads its choices from the address", () => {
  assert.deepEqual(pageQuery("#page/costs?team=group%3Aweb&q=a?b"), { team: "group:web", q: "a?b" });
  assert.deepEqual(pageQuery("#page/costs"), {});
});

test("the styles that a page of an operator's own may name exist, and the design lists them", () => {
  const read = path => readFileSync(new URL("../../../" + path, import.meta.url), "utf8");
  const components = read("npm/ui-kit/src/components.css");
  const theme = read("npm/ui-kit/src/theme.css");
  const design = read("docs/design/ui-bundles.md");
  for (const name of ["sk-button", "sk-badge"]) {
    assert.match(components, new RegExp(`^\\.${name} \\{`, "m"), name);
    assert.ok(design.includes("`" + name + "`"), name);
  }
  for (const name of ["--fg", "--muted", "--card", "--line", "--accent"]) {
    assert.match(theme, new RegExp(`^\\s*${name}:`, "m"), name);
    assert.ok(design.includes("`" + name + "`"), name);
  }
});
