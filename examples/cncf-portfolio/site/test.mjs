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
assert.match(sel("#summary").textContent, /269/);
sel("#search").value = "openfga";
sel("#search").oninput();
assert.match(sel(".row strong").textContent, /OpenFGA/);
visit("projects?signal=gap");
assert.equal(sel("#summary").textContent, "27 matching projects");
sel('[data-page="1"]').click();
assert.match(sel(".pager").textContent, /Page 2/);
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
sel("#stage").value = "graduated";
sel("#stage").dispatchEvent(new w.Event("change"));
assert.match(sel(".guide").textContent, /31 repositories/);
for (const lang of ["go", "rust", "js", "python"]) {
  visit("languages/" + lang);
  assert.ok(sel(".languageTabs [aria-current]"));
  for (const button of [...w.document.querySelectorAll("[data-choice]")]) {
    sel('[data-choice="' + button.dataset.choice + '"]').click();
    assert.equal(sel("[data-choice][aria-pressed=true]").dataset.choice, button.dataset.choice);
  }
  visit("history/" + lang + "?metric=analysis");
  assert.equal(w.document.querySelectorAll(".timeBar").length, 4);
  assert.ok(sel(".historyRow"));
}
visit("languages/go?tool=test&filter=delegated");
assert.match(sel("#traces").textContent, /Kubernetes/);
visit("project/kubernetes");
assert.match(sel(".trace").textContent, /hack\/make-rules\/test.sh/);
visit("standards/testing");
assert.match(sel(".panel h2").textContent, /Test entry point/);
visit("compare/openfga/kubernetes");
assert.match(sel(".compare").textContent, /OpenFGA/);
visit("standards/go-tests");
assert.match(sel(".panel h2").textContent, /Go test/);
visit("project/openfga");
sel("#role").value = "docs";
sel("#role").onchange();
assert.doesNotMatch(sel("#repos").textContent, /community/);
for (const p of w.study.projects) {
  visit("project/" + p.key);
  assert.equal(sel("h1").textContent, p.name);
  assert.ok(sel("#save"));
  for (const a of w.document.querySelectorAll("main a")) {
    assert.ok(a.href.startsWith("https://"), a.href);
  }
}
w.study.projects[0].name = "<img src=x onerror=alert(1)>";
visit("project/" + w.study.projects[0].key);
assert.equal(sel("main img"), null);
console.log(
  "Verified directory, pagination, four language guides, history, delegation, stage, roles, comparison, standards and 269 project pages",
);
w.close();
