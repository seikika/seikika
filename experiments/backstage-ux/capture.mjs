#!/usr/bin/env node
// Screenshots, page measurements and recorded tasks for one portal.
//   node capture.mjs seikika|backstage OUT [--tasks-only]   ONLY=D6,D7 records just those tasks
// Both portals must be running (README.md). SEIKIKA_URL, SEIKIKA_SIGNED_OUT_URL and BACKSTAGE_URL say
// where. Writes OUT/<page>-<size>-<scheme>.jpg, OUT/<page>-full.jpg, OUT/task-<id>.jpg and OUT/measures.json.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";

const require = createRequire(new URL("../../npm/report-ui/package.json", import.meta.url));
const { chromium } = require("playwright");
const axeSource = readFileSync(require.resolve("axe-core/axe.min.js"), "utf8");
const { pages, tasks, states, enter, base } = await import(`./${process.argv[2]}.mjs`);
const out = process.argv[3];
mkdirSync(out, { recursive: true });
const sizes = { desktop: { width: 1280, height: 800 }, phone: { width: 390, height: 844 } };
const browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE });
const measures = { pages: {}, states: {}, tasks: {} };

async function open(size, scheme) {
  const context = await browser.newContext({ viewport: sizes[size], colorScheme: scheme, reducedMotion: "reduce" });
  const page = await context.newPage();
  await enter(page);
  return page;
}
/** Wait until the text on the page has stopped changing for a moment. */
async function settle(page) {
  let last = "", same = 0;
  for (let i = 0; i < 40 && same < 3; i++) {
    await page.waitForTimeout(250);
    const now = await page.evaluate(() => document.body.innerText + document.querySelectorAll("*").length);
    same = now === last ? same + 1 : 0;
    last = now;
  }
}
async function measure(page) {
  await page.addScriptTag({ content: axeSource }).catch(() => page.evaluate(axeSource));
  return page.evaluate(async () => {
    const tags = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
    const result = await window.axe.run(document, { resultTypes: ["violations"], runOnly: { type: "tag", values: tags } });
    return {
      axe: result.violations.filter((v) => ["serious", "critical"].includes(v.impact)).map((v) => `${v.id} x${v.nodes.length}`),
      sidewaysScroll: Math.max(0, document.documentElement.scrollWidth - innerWidth),
      pageHeight: document.documentElement.scrollHeight,
      // What a phone's reader has to push aside to read: elements wider than the box they scroll in.
      cutOff: [...document.querySelectorAll("main *")].filter((e) => e.clientWidth > 0 && e.scrollWidth > e.clientWidth + 1 && ["auto", "scroll"].includes(getComputedStyle(e).overflowX))
        .map((e) => `${e.getAttribute("aria-label") ?? e.className ?? e.tagName} by ${e.scrollWidth - e.clientWidth}`).slice(0, 5),
      firstCard: Math.round(document.querySelector("main .kind-cards > *")?.getBoundingClientRect().top ?? -1),
    };
  });
}
const shot = (page, name, fullPage = false) => page.screenshot({ path: `${out}/${name}.jpg`, type: "jpeg", quality: 82, fullPage });

async function capturePages(size, scheme) {
  const page = await open(size, scheme);
  for (const [name, route] of Object.entries(pages)) {
    if (typeof route === "string") await page.goto(base + route);
    else await route(page);
    await settle(page);
    await shot(page, `${name}-${size}-${scheme}`);
    (measures.pages[name] ??= {})[`${size}-${scheme}`] = await measure(page);
    if (size === "desktop" && scheme === "light") await shot(page, `${name}-full`, true);
  }
  await page.context().close();
}
async function captureStates() {
  for (const [name, state] of Object.entries(states)) {
    const page = await open("desktop", "light");
    await state(page);
    await page.waitForTimeout(1500);
    await shot(page, `state-${name}`);
    await page.context().close();
  }
}
/** Each task counts what a person does: clicks, characters typed, and other keys. */
async function runTasks() {
  for (const [id, task] of Object.entries(tasks)) {
    if (process.env.ONLY && !process.env.ONLY.split(",").includes(id)) continue;
    const page = await open("desktop", "light");
    await page.goto(base + "/");
    await settle(page);
    const record = { clicks: 0, typed: 0, keys: 0, steps: [] };
    const hands = {
      page, settle: () => settle(page),
      async click(what, target) { record.clicks++; record.steps.push(`click ${what}`); await target.click({ timeout: 8000 }); await settle(page); },
      async type(what, target, text) { record.typed += text.length; record.steps.push(`type "${text}" in ${what}`); await target.fill(text); await settle(page); },
      async key(name) { record.keys++; record.steps.push(`press ${name}`); await page.keyboard.press(name); await settle(page); },
      async choose(what, target, value) { record.clicks += 2; record.steps.push(`choose ${value} in ${what}`); await target.selectOption({ label: value }); await settle(page); },
    };
    try {
      const done = await task(hands);
      record.done = done === undefined ? true : done;
    } catch (error) {
      record.done = "script stopped: " + String(error.message).split("\n")[0];
    }
    await shot(page, `task-${id}`);
    await shot(page, `task-${id}-full`, true);
    measures.tasks[id] = record;
    await page.context().close();
  }
}
const jobs = [runTasks()];
if (!process.argv.includes("--tasks-only")) jobs.push(captureStates(), ...["desktop", "phone"].flatMap((size) => ["light", "dark"].map((scheme) => capturePages(size, scheme))));
await Promise.all(jobs);
await browser.close();
writeFileSync(`${out}/measures.json`, JSON.stringify(measures, null, 1) + "\n");
for (const [id, task] of Object.entries(measures.tasks)) console.log(id, task.done, `${task.clicks} clicks, ${task.typed} typed, ${task.keys} keys`);
