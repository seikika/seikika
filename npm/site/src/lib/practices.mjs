// Build-only projection. Only the already-public organization inventory may reach these views.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const hash = input => createHash("sha256").update(input).digest("hex");
const compiled = JSON.parse(readFileSync(".generated/practices.json", "utf8"));
export const library = compiled.library;
export const reviewed = compiled.public.reviewed;
export const base = (process.env.SEIKIKA_DOCS_CHANNEL === "next" ? "/next" : "");
export const guide = slug => base + "/practices/" + slug + "/";
export const inventory = base + "/demo/organization/";
export const directory = base + "/demo/practices/";
export const collected = process.env.SEIKIKA_ORG_AS_OF || null;
export const labels = { pass: "Passed", fail: "Needs attention", unknown: "Unknown" };

export function assemble(data, rows, raw) {
  if (!data) return [];
  if (hash(raw) !== compiled.public.digest) throw Error("Rebuild practices for this exact organization report");
  const results = compiled.public.results;
  const repos = rows.map(row => {
    const key = "repository:" + row.name;
    const entry = data.entities[key].fields;
    if (entry.visibility !== "public" || entry.commit !== row.revision && (entry.commit || row.revision))
      throw Error("Mismatched repository revision");
    const file = path => path && row.revision && !path.split("/").some(s => ["", ".", ".."].includes(s))
      ? row.url + "/blob/" + row.revision + "/" + path.split("/").map(encodeURIComponent).join("/") : null;
    const files = { readme: file(entry.readme), license: file(entry.license), ownership: file(entry.codeowners?.path) };
    const observed = {
      readme: entry.readme && entry.readmeWords != null ? entry.readme + " · " + entry.readmeWords + " words" : null,
      license: entry.license ? entry.license + (entry.licenseHasContent ? " contains text" : " has no readable text") : null,
      ownership: entry.codeowners?.path ? entry.codeowners.path + " · " + entry.codeowners.rules.length +
        " rules" + (entry.codeowners.rules.length ? " · first pattern " + entry.codeowners.rules[0].pattern : "") : null,
    };
    const id = row.name.split("/")[1];
    const practices = Object.entries(results[key].practices).map(([slug, outcome]) => {
      const checks = Object.values(library[slug].facts);
      const signals = (row.rules || []).filter(rule => checks.includes(rule.key));
      return { ...outcome, slug, signals, observation: observed[slug], source: files[slug], anchor: id + "-" + slug };
    });
    return { ...row, id, role: results[key].role, state: results[key].state,
      practices, workflows: [], incomplete: !!entry.workflowError || !!row.error };
  });
  const byName = new Map(repos.map(row => [row.name, row]));
  for (const key of data.catalog.Workflow ?? []) {
    const f = data.entities[key].fields;
    const repo = byName.get(f.repository.toLowerCase());
    if (!repo?.revision || f.commit !== repo.revision || f.visibility !== "public" ||
        !/^\.github\/workflows\/[^/]+\.ya?ml$/i.test(f.path))
      throw Error("Unbound workflow revision or path");
    const findings = f.audited === true && Array.isArray(f.findings) ? f.findings : [];
    const path = f.path.split("/").map(encodeURIComponent).join("/");
    const anchor = repo.id + "-workflow-" + hash(f.path).slice(0, 16);
    repo.workflows.push({ ...results[key], slug: "workflows", path: f.path, findings, anchor,
      source: repo.url + "/blob/" + f.commit + "/" + path, error: f.auditError });
  }
  for (const row of repos) {
    const all = [...row.practices, ...row.workflows];
    row.passed = row.practices.filter(p => p.status === "pass").length;
    row.gaps = row.practices.filter(p => p.status === "fail").length;
    row.audited = row.workflows.filter(w => w.status !== "unknown").length;
    row.affected = row.workflows.filter(w => w.status === "fail").length;
    for (const p of all) {
      const record = { repository: row.name, revision: row.revision ?? null, ...p };
      const digest = hash(JSON.stringify(record));
      p.digest = digest;
      p.href = inventory + "?at=" + (row.revision || "unknown") + "&proof=" + digest + "#" + p.anchor;
      const body = ["Public assessment correction", row.name, "Revision: " + (row.revision || "unavailable"),
        "Standard: " + p.id, "Edition: " + p.edition, "Result: " + p.status, "https://seikika.com" + p.href,
        "", "What is incorrect? Include only public evidence."].join("\n");
      p.dispute = "https://github.com/seikika/seikika/issues/new?title=" +
        encodeURIComponent("Review " + row.name + " · " + library[p.slug].short) + "&body=" + encodeURIComponent(body);
      p.record = JSON.stringify({ ...record, collected, digest }, null, 2);
    }
  }
  return repos;
}
