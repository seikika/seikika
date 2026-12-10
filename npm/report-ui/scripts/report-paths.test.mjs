import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { configureRouting, hrefTo, routeOfUrl } from "../src/lib/nav.ts";
import { pagePath, reportPaths, reportRoutes, routeTitle, trackRoute } from "../src/report-paths.mjs";

const fixture = name => JSON.parse(readFileSync(new URL("../fixtures/" + name + ".json", import.meta.url), "utf8"));
const decoded = route => route.split("/").map(part => decodeURIComponent(part)).join("/");

test("every link the report writes in path mode has a page, and the page reads back as the same route", () => {
  for (const name of ["s4s", "openfga", "starter", "s4s-assessments"]) {
    const data = fixture(name);
    const pages = reportPaths(data);
    const paths = new Set(pages.map(page => page.path));
    // pagePath switches the routing mode back to hash, so these are listed before path mode starts.
    const unserved = reportRoutes(data).filter(route => pagePath(route) === null);
    configureRouting({ mode: "path", base: "/report" });
    try {
      for (const { path, route } of pages) {
        const href = hrefTo(route);
        assert.equal(decodeURIComponent(href), "/report/" + (path ? path + "/" : ""), route);
        const read = routeOfUrl(new URL(href, "https://seikika.com"));
        assert.equal(decoded(read ?? ""), decoded(route), href);
      }
      // No static file can serve an id with `?`, `#`, `%`, a backslash, a space or a control character, or with
      // a `.` or `..` segment, such as a finding's `crate:x#rule` or a workspace root's `unit:repository/.`;
      // a link to one opens inside the report.
      for (const route of unserved) {
        const id = decoded(route);
        const unsafe = /[?#%\\\s]|\/\.\.?(\/|$)/.test(id) || [...id].some(ch => ch.charCodeAt(0) < 0x20 || ch.charCodeAt(0) === 0x7f);
        assert.ok(unsafe, name + ": " + route + " has no page, though a static file could serve it");
        assert.equal(decoded(routeOfUrl(new URL(hrefTo(route), "https://seikika.com")) ?? ""), decoded(route), route);
      }
    } finally {
      configureRouting({ mode: "hash" });
    }
    assert.equal(paths.size, reportRoutes(data).length - unserved.length, name + ": no two routes share a page");
  }
});

test("a report lists its sections, kinds, entities, scorecards, rules, tracks and campaigns", () => {
  const data = fixture("s4s");
  const paths = new Set(reportPaths(data).map(page => page.path));
  for (const path of ["", "meta", "catalog", "tracks", "campaigns", "scorecards", "assessments", "rubrics", "catalog/Crate",
    "entity/crate:seikika-cli", "scorecard/maintainer-skill", "rule/maintainer-skill/has-example", "track/ci-and-supply-chain",
    "campaign/close-review-findings", "compare/vs-backstage-capabilities"]) assert(paths.has(path), path);
  assert(!paths.has("track/delivery"), "a track with a title is listed at its title's address only");
});

test("an id no static file can serve has no page", () => {
  assert.equal(pagePath("entity/" + encodeURIComponent("doc:a b.md")), null);
  assert.equal(pagePath("entity/" + encodeURIComponent("doc:100%.md")), null);
  assert.equal(pagePath("rule/" + encodeURIComponent("@team/card") + "/rule"), null);
  assert.equal(pagePath("entity/" + encodeURIComponent("doc:a/../b")), null);
  assert.equal(pagePath("entity/" + encodeURIComponent("doc:docs/plan.md")), "entity/doc:docs/plan.md");
  assert.equal(pagePath("scorecard/" + encodeURIComponent("@benchmark-authoring/benchmark-authoring")), "scorecard/@benchmark-authoring/benchmark-authoring");
  assert.equal(pagePath("overview"), "");
});

test("a link to an id with no page still opens it inside the report", () => {
  configureRouting({ mode: "path", base: "/report" });
  try {
    for (const id of ["unit:repository/.", "code-unit:repository/.", "doc:a/../b", "finding:crate-design/crate:seikika-api#small-contract", "doc:a b.md"]) {
      const route = "entity/" + encodeURIComponent(id);
      const read = routeOfUrl(new URL(hrefTo(route), "https://seikika.com"));
      assert.equal(decoded(read ?? ""), decoded(route), id);
    }
    const rule = "rule/" + encodeURIComponent("card") + "/" + encodeURIComponent("a/./b");
    assert.equal(decoded(routeOfUrl(new URL(hrefTo(rule), "https://seikika.com")) ?? ""), decoded(rule));
  } finally {
    configureRouting({ mode: "hash" });
  }
  assert.equal(pagePath("entity/" + encodeURIComponent("unit:repository/.")), null);
  assert.equal(pagePath("entity/" + encodeURIComponent("unit:cargo/crates/seikika-cli")), "entity/unit:cargo/crates/seikika-cli");
});

test("a track's address is its title's slug unless another track claims it", () => {
  const data = { tracks: { a: { title: "Code quality" }, b: { title: "Code Quality!" }, c: { title: "Docs" }, docs: {} } };
  assert.equal(trackRoute(data, "a"), "track/a");
  assert.equal(trackRoute(data, "c"), "track/c");
  assert.equal(trackRoute({ tracks: { a: { title: "Code quality" } } }, "a"), "track/code-quality");
});

test("a page's title names what it shows before the report loads", () => {
  const data = fixture("s4s");
  assert.equal(routeTitle(data, ""), "Seikika for Seikika");
  assert.equal(routeTitle(data, "catalog/Crate"), "Crate · Seikika for Seikika");
  assert.equal(routeTitle(data, "track/ci-and-supply-chain"), "CI and supply chain · Seikika for Seikika");
  assert.equal(routeTitle(data, "campaign/close-review-findings"), "Close the open review findings · Seikika for Seikika");
});

test("a malformed address reads as a route, not an error", () => {
  configureRouting({ mode: "path", base: "/report" });
  assert.equal(routeOfUrl(new URL("https://seikika.com/report/entity/%E0/")), "entity/%E0");
});
