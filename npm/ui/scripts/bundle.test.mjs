import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import test from "node:test";
import { runInNewContext } from "node:vm";
import { checkBudget, inventory } from "./budget.mjs";
import { mermaidDelivery } from "./delivery.mjs";
import { reportBody, sharedTemplate, wrapClient } from "./report.mjs";

test("only the pinned jsDelivr build allows an off-site diagram script", () => {
  const bytes = Buffer.from("test library");
  const integrity = "sha384-" + createHash("sha384").update(bytes).digest("base64");
  const local = mermaidDelivery(undefined, "13.0.0", bytes);
  assert.equal(local.script, null);
  assert.match(local.policy, /script-src 'self';/);
  const mirror = mermaidDelivery("mirror", "13.0.0", bytes);
  assert.equal(mirror.policy, local.policy);
  assert.ok(mirror.script.includes('src="/vendor/mermaid@13.0.0/dist/mermaid.min.js"'));
  const cdn = mermaidDelivery("jsdelivr", "13.0.0", bytes);
  assert.ok(cdn.script.includes('src="https://cdn.jsdelivr.net/npm/mermaid@13.0.0/dist/mermaid.min.js"'));
  assert.ok(cdn.policy.includes(`script-src 'self' '${integrity}';`));
  for (const { script, policy } of [cdn, mirror]) {
    assert.ok(script.includes(`integrity="${integrity}" crossorigin="anonymous" referrerpolicy="no-referrer"`));
    assert.match(policy, /default-src 'none';/);
    assert.match(policy, /sandbox allow-scripts$/);
    assert.doesNotMatch(policy, /https:|allow-same-origin/);
  }
  assert.throws(() => mermaidDelivery("https://example.org", "13.0.0", bytes), /SEIKIKA_MERMAID/);
  assert.throws(() => mermaidDelivery("jsdelivr", "latest", bytes), /exact/);
});

test("the shared body is a classic script without module dependencies or HTML breakouts", () => {
  const source = 'const value="seikika-report-data";globalThis.result=value;export{value as a};';
  const context = {};
  runInNewContext(wrapClient(reportBody(source)), context);
  assert.equal(context.result, "seikika-report-data");
  for (const bad of ['import "file";', 'import("file");', 'const unsafe="</ScRiPt>";']) {
    assert.throws(() => reportBody(bad + source));
  }
  assert.throws(() => reportBody(source + "alert(1)"));
  assert.throws(() => reportBody("export{value};"));
});

test("count both encodings, exclude lazy assets from startup and count shared bytes once", () => {
  const files = new Map([
    ["report.js", { plain: 100, gzip: 30 }],
    ["index.css", { plain: 40, gzip: 10 }],
    ["mermaid.js", { plain: 400, gzip: 150 }],
    ["lazy.js", { plain: 10, gzip: 4 }],
  ]);
  const html = '<link href="/assets/index.css"><script src="/assets/report.js"></script>';
  const totals = inventory(files, html, { diagram: 5, template: 10, client: 20, report: 155 });
  assert.deepEqual(totals, {
    plain: 550, gzip: 194, mermaid: 550, styles: 50, initialGzip: 40, offline: 30,
    embedded: 779 + Buffer.byteLength(html), report: 155,
  });
  checkBudget(totals, false, false);
  assert.throws(() => checkBudget(totals, true, true), /Mermaid/);
  assert.throws(() => checkBudget({ ...totals, mermaid: 0 }, false, false), /Mermaid/);
  for (const [metric, limit] of Object.entries({ embedded: 6100000, initialGzip: 525000, styles: 300000, offline: 4096, report: 1650000 })) {
    checkBudget({ ...totals, [metric]: limit }, false, false);
    assert.throws(() => checkBudget({ ...totals, [metric]: limit + 1 }, false, false), new RegExp(metric));
  }
  const large = { ...totals, mermaid: 0, embedded: 2500001 };
  assert.throws(() => checkBudget(large, true, false), /embedded/);
  checkBudget(large, true, true);
});

test("shared CSS must preserve report rules and the separate layout stylesheet", () => {
  const css = ".seikika-report [data-v-deadbeef]{color:red}";
  const shell = "<style>body{margin:0}</style><style>" + css + "</style>";
  assert.equal(sharedTemplate(shell, css.replace("deadbeef", "01234567")), "<style>body{margin:0}</style><style>/*REPORT_CSS*/</style>");
  assert.throws(() => sharedTemplate(shell, css.replace("red", "blue")));
  assert.throws(() => sharedTemplate(shell + shell, css));
  assert.throws(() => sharedTemplate("", css));
});
