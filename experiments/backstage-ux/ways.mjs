#!/usr/bin/env node
// Records tasks done with the keyboard alone, by touch on a phone, or with the Orca screen reader.
//   node ways.mjs seikika|backstage keyboard|phone|reader OUT [TASK...]
// `reader` sends real keys to Orca and Chromium with orca/hear.mjs, and records what is spoken. Writes OUT/<way>.json, OUT/<way>-<task>.txt
// and one picture for each step of a phone task.
import { mkdirSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";

const [, , portal, way, out, ...only] = process.argv;
const { chromium } = createRequire(new URL("../../npm/report-ui/package.json", import.meta.url))("playwright");
const { enter, base, reader: readerHome } = await import(`./${portal}.mjs`);
const { [way]: routes } = await import(`./ways-${portal}.mjs`);
mkdirSync(out, { recursive: true });
const wanted = Object.entries(routes).filter(([id]) => !only.length || only.includes(id));

async function settle(page) {
  let last = "", same = 0;
  for (let i = 0; i < 40 && same < 3; i++) {
    await page.waitForTimeout(150);
    const now = await page.evaluate(() => document.body.innerText + document.querySelectorAll("*").length).catch(() => "");
    same = now === last ? same + 1 : 0;
    last = now;
  }
}
/** What has the focus, as assistive technology would name it, and where it is. */
const focused = (page) => page.evaluate(() => {
  let e = document.activeElement;
  const active = e?.getAttribute("aria-activedescendant");
  if (active) e = document.getElementById(active) ?? e;
  if (!e || e === document.body) return { name: "(nothing)", role: "", box: null };
  const label = e.labels?.[0]?.innerText || e.getAttribute("aria-labelledby")?.split(" ").map((id) => document.getElementById(id)?.innerText ?? "").join(" ");
  const box = e.getBoundingClientRect();
  return {
    name: (e.getAttribute("aria-label") || label || e.innerText || e.getAttribute("placeholder") || e.getAttribute("title") || "").replace(/\s+/g, " ").trim().slice(0, 90),
    role: e.getAttribute("role") || e.tagName.toLowerCase(),
    href: e.closest("a")?.getAttribute("href") ?? "",
    box: box.width && box.height ? { x: box.x, y: box.y, width: box.width, height: box.height } : null,
  };
});
const clipOf = ({ box }, { width, height }) => {
  const x = Math.max(0, box.x - 6), y = Math.max(0, box.y - 6);
  return { x, y, width: Math.min(width - x, box.width + 12), height: Math.min(height - y, box.height + 12) };
};

async function keyboard(id, route) {
  const size = { width: 1280, height: 800 };
  const context = await browser.newContext({ viewport: size, reducedMotion: "reduce" });
  const page = await context.newPage();
  await enter(page);
  await page.goto(base + "/");
  await settle(page);
  const record = { keys: 0, typed: 0, stops: [], steps: [] };
  let before;
  /** The last stop is judged once the focus has moved on: its place is then drawn without it. */
  const judge = async () => {
    if (!before?.clip) return;
    const now = await page.screenshot({ clip: before.clip }).catch(() => undefined);
    const still = await page.evaluate(([x, y]) => scrollX === x && scrollY === y, before.scroll).catch(() => false);
    if (now && still && before.url === page.url()) before.stop.seen = !now.equals(before.picture);
    before = undefined;
  };
  const press = async (key, times = 1) => {
    for (let i = 0; i < times; i++) {
      await page.keyboard.press(key);
      record.keys++;
      await page.waitForTimeout(key.includes("Tab") || key.startsWith("Arrow") ? 60 : 200);
      if (!key.includes("Tab") && !key.startsWith("Arrow")) await settle(page);
      await judge();
      const at = await focused(page);
      const stop = { key, name: at.name, role: at.role, href: at.href };
      record.stops.push(stop);
      const inside = at.box && at.box.y + at.box.height > 0 && at.box.y < size.height && at.box.x < size.width && at.box.x + at.box.width > 0;
      if (at.box && !inside) stop.offscreen = true;
      if (inside && key.includes("Tab")) {
        const clip = clipOf(at, size);
        before = { stop, clip, url: page.url(), scroll: await page.evaluate(() => [scrollX, scrollY]), picture: await page.screenshot({ clip }) };
      }
    }
  };
  const hands = {
    page, press, settle: () => settle(page),
    at: () => record.stops.at(-1) ?? { name: "" },
    /** Tab until something with this name has the focus. */
    async tabTo(name, { key = "Tab", limit = 150, href = "" } = {}) {
      for (let i = 0; i < limit; i++) {
        await press(key);
        const at = record.stops.at(-1);
        if (name.test(at.name) && (at.href ?? "").includes(href)) { record.steps.push(`${key} x${i + 1} to "${at.name}"`); return; }
      }
      throw new Error(`no stop named ${name} within ${limit}`);
    },
    async type(text) { await page.keyboard.type(text, { delay: 15 }); record.typed += text.length; record.steps.push(`type "${text}"`); await settle(page); },
    async key(key, times) { await press(key, times); record.steps.push(times > 1 ? `${key} x${times}` : key); },
  };
  try { record.done = await route(hands) ?? true; } catch (error) { record.done = "stopped: " + String(error.message).split("\n")[0]; }
  await page.screenshot({ path: `${out}/keyboard-${id}.jpg`, type: "jpeg", quality: 80 });
  const judged = record.stops.filter((stop) => stop.seen !== undefined);
  record.unseen = judged.filter((stop) => !stop.seen).map((stop) => stop.name || stop.role);
  record.judged = judged.length;
  await context.close();
  writeFileSync(`${out}/keyboard-${id}.txt`, record.steps.join("\n") + "\n\nStops:\n" + record.stops.map((stop, i) => `${i + 1}. ${stop.key} -> ${stop.role} "${stop.name}"${stop.seen === false ? "  FOCUS NOT VISIBLE" : ""}${stop.offscreen ? "  OFF SCREEN" : ""}`).join("\n") + "\n");
  return { done: record.done, keys: record.keys, typed: record.typed, steps: record.steps, judged: record.judged, unseen: record.unseen };
}

async function phone(id, route) {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, reducedMotion: "reduce" });
  const page = await context.newPage();
  await enter(page);
  await page.goto(base + "/");
  await settle(page);
  const record = { taps: 0, typed: 0, scrolled: 0, steps: [] };
  let shots = 0;
  const shot = () => page.screenshot({ path: `${out}/phone-${id}-${++shots}.jpg`, type: "jpeg", quality: 75 });
  /** Scroll as a thumb would, until the target is on the screen below any fixed header. */
  const reach = async (target) => {
    await target.waitFor({ timeout: 8000 });
    const from = (await target.boundingBox())?.y ?? 0;
    if (from > 780 || from < 60) {
      await target.evaluate((e) => e.scrollIntoView({ block: "center" }));
      await page.waitForTimeout(200);
      const to = (await target.boundingBox())?.y ?? 0;
      record.scrolled += Math.round(Math.abs(from - to));
      await shot();
    }
  };
  const hands = {
    page, settle: () => settle(page),
    async tap(what, target) { await reach(target); await target.tap({ timeout: 8000 }); record.taps++; record.steps.push(`tap ${what}`); await settle(page); await shot(); },
    async type(what, target, text) { await reach(target); await target.tap({ timeout: 8000 }); record.taps++; await target.fill(text); record.typed += text.length; record.steps.push(`type "${text}" in ${what}`); await settle(page); await shot(); },
    async choose(what, target, label) { await reach(target); await target.selectOption({ label }); record.taps += 2; record.steps.push(`choose ${label} in ${what}`); await settle(page); },
    async read(what, target) { await reach(target); record.steps.push(`read ${what}`); return target.isVisible(); }, // settled: reach waits for the target
  };
  await shot();
  try { record.done = await route(hands) ?? true; } catch (error) { record.done = "stopped: " + String(error.message).split("\n")[0]; await shot(); }
  await context.close();
  writeFileSync(`${out}/phone-${id}.txt`, record.steps.join("\n") + "\n");
  return record;
}

async function reader(id, route) {
  const { start } = await import("./orca/hear.mjs");
  const sr = await start({ url: base + (readerHome ?? "/"), width: 1280, height: 900 });
  let presses = 0, typed = 0, done;
  const said = () => sr.heard().map((one) => one.text).join("\n");
  const hands = {
    page: sr.page, said, last: () => sr.heard().slice(-3).map((one) => one.text).join(" "), wait: (ms) => sr.wait(ms),
    async key(key, times = 1) { for (let i = 0; i < times; i++) { await sr.press(key); presses++; } },
    async type(text) { await sr.type(text); typed += text.length; },
    /** Press a key until Orca says something that matches. `href` settles which of several with the same words is meant. */
    async until(key, words, limit = 60, href = "") {
      for (let i = 0; i < limit; i++) {
        const from = sr.heard().length;
        await sr.press(key); presses++;
        if (!words.test(sr.heard().slice(from).map((one) => one.text).join(" "))) continue;
        if (!href || (await sr.page.evaluate(() => document.activeElement?.getAttribute("href") ?? "")).includes(href)) return;
      }
      throw new Error(`${key} x${limit} never said ${words}`);
    },
  };
  try {
    if (portal === "backstage") { await sr.page.getByRole("button", { name: "Enter" }).click({ timeout: 8000 }).catch(() => {}); }
    await sr.wait(3000);
    done = await route(hands) ?? true;
  } catch (error) { done = "stopped: " + String(error.message).split("\n")[0]; }
  writeFileSync(`${out}/reader-${id}.txt`, sr.text({ times: false }));
  const utterances = sr.heard().length;
  await sr.stop();
  return { done, presses, typed, utterances };
}

const browser = way === "reader" ? undefined : await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE });
const results = {};
for (const [id, route] of wanted) {
  results[id] = await { keyboard, phone, reader }[way](id, route);
  console.log(id, JSON.stringify(results[id]).slice(0, 500));
}
await browser?.close();
writeFileSync(`${out}/${way}${only.length ? "-" + only.join("-") : ""}.json`, JSON.stringify(results, null, 1) + "\n");
