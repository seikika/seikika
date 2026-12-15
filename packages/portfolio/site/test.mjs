// Optional DOM checks. Resolve jsdom from the operator's test installation.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
const { JSDOM } = createRequire(import.meta.url)("jsdom");
const read = (name) => readFileSync(join(process.argv[2], name), "utf8");
const { window: w } = new JSDOM(read("index.html"), {
  url: "https://example.test/",
  runScripts: "outside-only",
});
w.scrollTo = () => {};
w.HTMLElement.prototype.scrollIntoView = () => {};
const sel = (q) => w.document.querySelector(q);
w.eval(read("data.js"));
w.eval(read("portal.js") + "\n" + read("guide.js") + "\nwindow.navigate=render;");
function visit(path) {
  w.history.replaceState(null, "", "#" + path);
  w.navigate();
  assert.ok(sel("main h1"));
  assert.doesNotMatch(sel("main").textContent, /undefined|NaN/);
}
const rows = w.study.projects;
assert.equal(sel("#summary").textContent, rows.length + " matching projects");
sel("#search").value = rows[0].name;
sel("#search").oninput();
assert.ok(sel(".row strong"));
visit("projects");
if (rows.length > 20) {
  sel('[data-page="1"]').click();
  assert.match(sel(".pager").textContent, /Page 2/);
}
visit("go");
for (const b of [...w.document.querySelectorAll("[data-tool]")]) {
  const key = b.dataset.tool;
  sel('[data-tool="' + key + '"]').click();
  assert.equal(sel("[aria-pressed=true]").dataset.tool, key);
  assert.equal(
    sel("#summary").textContent,
    w.study.projects.filter((p) => p.go?.paths[key]).length + " matching projects",
  );
}
const stage = rows.find((r) => r.go)?.stage;
sel("#stage").value = stage;
sel("#stage").dispatchEvent(new w.Event("change"));
assert.ok(
  sel(".guide").textContent.includes(
    rows.filter((r) => r.go && r.stage === stage).length + " repositories",
  ),
);
for (const lang of ["go", "rust", "js", "python"]) {
  visit("languages/" + lang);
  assert.ok(sel(".languageTabs [aria-current]"));
  for (const button of [...w.document.querySelectorAll("[data-choice]")]) {
    sel('[data-choice="' + button.dataset.choice + '"]').click();
    assert.equal(sel("[data-choice][aria-pressed=true]").dataset.choice, button.dataset.choice);
  }
  visit("history/" + lang + "?metric=analysis");
  assert.equal(w.document.querySelectorAll(".timeBar").length, 4);
  if (rows.some((r) => r.guide?.roots[lang])) assert.ok(sel(".historyRow"));
}
visit("standards/testing");
assert.match(sel(".panel h2").textContent, /Test entry point/);
visit("compare");
assert.equal(w.document.querySelectorAll(".compare select").length, 2);
visit("languages/go");
assert.ok(sel(".lesson"));
const grouped = rows.find((r) => r.clo.length > 1);
if (grouped) {
  visit("project/" + grouped.key);
  sel("#role").value = grouped.clo[0][5];
  sel("#role").onchange();
  assert.ok(sel("#repos").textContent.includes(grouped.clo[0][0]));
}
for (const p of w.study.projects) {
  visit("project/" + p.key);
  assert.equal(sel("h1").textContent, p.name);
  assert.ok(sel("#save"));
  if (p.guide && Object.keys(p.guide.roots).length) {
    assert.ok(sel(".strength"));
    if (w.study.profile.corrections) assert.ok(sel(".strength a[href*=issues]").href.includes(p.sha));
  }
  for (const a of w.document.querySelectorAll("main a")) {
    assert.ok(a.href.startsWith("https://"), a.href);
  }
}
w.study.projects[0].name = "<img src=x onerror=alert(1)>";
visit("project/" + w.study.projects[0].key);
assert.equal(sel("main img"), null);
console.log(
  "Verified directory, pagination, four language guides, history, delegation, stage, roles, comparison, standards and all project pages",
);
w.close();
