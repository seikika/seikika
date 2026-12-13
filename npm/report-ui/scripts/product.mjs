// Emit a self-contained report or measure it for verification/product/design.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { launchChromium } from "./chromium.mjs";

const read = path => readFileSync(new URL(path, import.meta.url), "utf8");
const snapshot = JSON.parse(read("../fixtures/openfga.json"));
const documentId = "doc:docs/check/README.md";
const workflowId = "workflow:.github/workflows/claude-code-review.yaml";
const miss = "zznone_728f93";
const level = "Stop filtering to lowest level none";
const documentRoute = "#catalog/Doc?view=cards&level=none";

export function fixture() {
  const template = read("../../../crates/seikika-cli/report-dist/report.html");
  const client = read("../../../crates/seikika-cli/report-dist/seikika-report.js");
  assert.equal(template.split("/*DATA*/").length, 2);
  assert.equal(template.split("/*CLIENT*/").length, 2);
  return template.replace("/*DATA*/", () => JSON.stringify(snapshot).replaceAll("<", "\\u003c"))
    .replace("/*CLIENT*/", () => client);
}

export async function observe(browser, html, route, width, readFacts) {
  const page = await browser.newPage({ viewport: { width, height: 850 }, locale: "en-US", reducedMotion: "reduce", serviceWorkers: "block" });
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  page.setDefaultTimeout(5000);
  try {
    await page.route("**/*", request => request.request().url() === "https://report.test/"
      ? request.fulfill({ contentType: "text/html", body: html })
      : request.abort());
    await page.goto("https://report.test/" + route);
    const collection = page.locator(".sk-collection");
    await collection.waitFor();
    const facts = await readFacts(page, collection);
    assert.deepEqual(errors, []);
    return facts;
  } finally {
    await page.close();
  }
}

async function rows(collection) {
  const ids = await collection.locator('a[href^="#entity/"]:visible').evaluateAll(links =>
    links.map(link => decodeURIComponent(link.hash.slice("#entity/".length))));
  const status = await collection.locator('.sk-collection-status[role="status"]:visible').innerText();
  return { status, count: ids.length, exact: ids.length === 1 && ids[0] === documentId };
}

export async function layout(page, collection) {
  await collection.locator(".kind-card").first().waitFor();
  const cards = await rows(collection);
  await collection.getByRole("button", { name: "Grid", exact: true }).click();
  await collection.getByRole("table").waitFor();
  const grid = await rows(collection);
  return {
    cards_count_correct: cards.status === "1 of 18 docs", cards_ids_exact: cards.exact,
    grid_count_correct: grid.status === "1 of 18 docs", grid_ids_exact: grid.exact,
  };
}

async function activate(page, action, field) {
  for (let i = 0; i < 40; i++) {
    await page.keyboard.press("Tab");
    if (await field.evaluate(e => e === document.activeElement)) return false;
    if (await action.evaluate(e => e === document.activeElement) && await action.isEnabled()) {
      await page.keyboard.press("Enter");
      return true;
    }
  }
  throw Error("Incomplete tab traversal");
}

export async function search(page, collection) {
  const chip = collection.getByRole("button", { name: level });
  await chip.waitFor();
  await collection.locator(".kind-card").first().waitFor();
  assert.ok((await rows(collection)).exact, "Expected one filtered document at start");
  const field = collection.getByRole("searchbox");
  await field.fill(miss);
  const clear = collection.getByRole("button", { name: "Clear search", exact: true });
  await collection.locator(".empty").waitFor();
  const empty = await rows(collection);
  const activated = await clear.count() === 1 && await clear.isVisible() && await activate(page, clear, field);
  const facts = { miss_status_zero: empty.status === "0 of 18 docs", miss_results: empty.count, clear_activated: activated };
  if (!activated) return facts;
  // Vue synchronously flushes this local-only transition in a microtask.
  const after = await rows(collection);
  const [path, query] = new URL(page.url()).hash.split("?");
  const params = new URLSearchParams(query);
  return {
    ...facts,
    query_cleared: await field.inputValue() === "" && !params.has("q"),
    scope_retained: path === "#catalog/Doc" && params.get("level") === "none"
      && await collection.getAttribute("data-layout") === "cards" && await chip.isVisible(),
    restored_ids_exact: after.exact,
    focus_on_editable_search: await field.isEditable() && await field.evaluate(e => e === document.activeElement),
  };
}

// The word must occupy space and have a visible, unobstructed center. A DOM string
// alone also matches display:none, transparent labels and hidden descendants.
function visibleWord(item, word) {
  const nodes = document.createTreeWalker(item, NodeFilter.SHOW_TEXT);
  const pattern = new RegExp("\\b" + word + "\\b", "i");
  for (let node = nodes.nextNode(); node; node = nodes.nextNode()) {
    const index = node.data.search(pattern);
    const parent = node.parentElement;
    if (index < 0 || !parent.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
    if (getComputedStyle(parent).color === "rgba(0, 0, 0, 0)") continue;
    const range = new Range();
    range.setStart(node, index);
    range.setEnd(node, index + word.length);
    const { x, y, width, height } = range.getBoundingClientRect();
    if (width && height && document.elementFromPoint(x + width / 2, y + height / 2) === parent) return true;
  }
  return false;
}

export async function pair(page, collection) {
  const card = collection.locator(".kind-card").filter({ hasText: workflowId });
  const facts = {};
  for (const [side, key] of [["affected", "ci-reliability"], ["control", "ci-speed"]]) {
    const score = snapshot.scores[key][workflowId];
    const sc = snapshot.scorecards[key];
    const missing = Object.keys(score.rules).filter(rule => score.rules[rule] === "unknown");
    assert.equal(score.level, "bronze");
    assert.ok(missing.length > 0);
    assert.equal(missing.some(rule => sc.rules[rule].level === "bronze"), side === "affected");
    const row = card.getByRole("listitem").filter({ hasText: sc.title });
    await row.evaluate(e => e.scrollIntoView({ block: "center", behavior: "instant" }));
    facts[side + "_bronze"] = await row.evaluate(visibleWord, "bronze");
    facts[side + "_inline_provisional"] = await row.evaluate(visibleWord, "provisional");
  }
  return facts;
}

export async function measure(browser, html, mode) {
  if (mode === "provisional") {
    const predicate = {};
    for (const width of [390, 1280]) {
      const values = await observe(browser, html, "#catalog/Workflow?view=cards", width, pair);
      for (const [name, value] of Object.entries(values)) predicate[name + "_" + width] = value;
    }
    return { predicateType: "https://seikika.com/evidence/workflow-pair/v2", predicate };
  }
  assert.ok(["search", "layout"].includes(mode));
  assert.equal(snapshot.catalog.Doc.length, 18);
  assert.deepEqual(snapshot.catalog.Doc.filter(id => snapshot.scores.docs[id].level === "none"), [documentId]);
  assert.ok(!JSON.stringify(snapshot).toLowerCase().includes(miss));
  const predicate = await observe(browser, html, documentRoute, 1280, mode === "search" ? search : layout);
  return { predicateType: "https://seikika.com/evidence/doc-" + mode + "/v1", predicate };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const mode = process.argv[2];
  if (mode === "fixture") {
    process.stdout.write(fixture());
  } else {
    const html = readFileSync(process.env.SEIKIKA_SUBJECT, "utf8");
    assert.ok(html === fixture(), "Expected the current build with the OpenFGA fixture");
    const browser = await launchChromium();
    try {
      console.log(JSON.stringify(await measure(browser, html, mode)));
    } finally {
      await browser.close();
    }
  }
}
