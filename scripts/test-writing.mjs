// Exercise the real project config. Isolated Vale rule tests cannot catch a broken path selector.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, matchesGlob } from "node:path";

function lint(path, input, ...options) {
  const result = spawnSync("vale", [
    "--no-global", "--config=.vale.ini", "--output=JSON", "--path=" + path, ...options, "--", input,
  ], { encoding: "utf8", timeout: 5000 });
  assert.equal(result.status, 0, path + ": " + (result.stderr || result.stdout || result.error));
  return (JSON.parse(result.stdout)[path] ?? []).map(alert => alert.Check).sort();
}

const sample = "You should simply check S4S. Clearly, [click here](guide.md) in order to proceed.";
function profile(path, ...rules) {
  assert.deepEqual(lint(path, sample, "--no-exit"),
    ["Shared.Links", "Shared.Wordiness", ...rules].sort(), path);
}
for (const path of ["README.md", "packages/demo/README.md", "npm/site/src/content/docs/start/page.md"]) {
  profile(path, "Readers.Ease", "Readers.Shorthand");
}
profile("docs/design/topic/choice.md", "Maintainers.Certainty");
profile("docs/plan.md", "Maintainers.Certainty");
profile("AGENTS.md", "Agents.Instructions");
profile("plugins/demo/skills/plan/SKILL.md", "Agents.Instructions");
assert.deepEqual(lint("docs/design/example.md", "Clearly S4S works.", "--minAlertLevel=warning"), []);
for (const path of ["docs/decisions/history.md", "docs/research-log/notes.md", "CHANGELOG.md",
  "experiments/demo/README.md", "packages/demo/tests/fixture/README.md", ".agents/skills/demo/SKILL.md"]) {
  assert.deepEqual(lint(path, sample, "--no-exit"), [], path);
}
assert.deepEqual(lint("npm/site/src/content/docs/start/page.mdx", `---
title: Simply
---
import Aside from "./Simply";
<Aside title="Simply">Simply check S4S.</Aside>

[Install](https://example.org/simply) and run \`simply\`.
`), ["Readers.Ease", "Readers.Shorthand"]);
assert.deepEqual(lint("npm/site/src/content/docs/maintainers/writing.md",
  "Avoid “simply.” Simply run the command."), ["Readers.Ease"]);

// Vale passes a path no profile covers. The task a person runs says so.
const uncovered = spawnSync("python3", ["scripts/check-writing.py", "docs/research-log/README.md"],
  { encoding: "utf8" });
assert.equal(uncovered.status, 1);
assert.match(uncovered.stderr, /not checked, no profile/);
const mixed = spawnSync("python3", ["scripts/check-writing.py", "docs/research-log/README.md", "docs/design/writing.md"],
  { encoding: "utf8" });
assert.equal(mixed.status, 0);
assert.match(mixed.stderr, /covers docs\/research-log\/README\.md$/m);
assert.match(mixed.stdout, /in 1 file/);

// Compare machine output with the native alerts, including clean files and locations.
if (process.argv.includes("--portal")) {
  const run = (program, ...args) => execFileSync(program, args, { encoding: "utf8", maxBuffer: 16 << 20 });
  const assignments = JSON.parse(readFileSync(".seikika/coverage.json")).assignments;
  const { files } = assignments.find(entry => entry.scorecard === "maintainer-writing");
  const paths = run("git", "ls-files", "-z", "--cached", "--others", "--exclude-standard")
    .split("\0").filter(path => files.some(pattern => matchesGlob(path, pattern)));
  const alerts = JSON.parse(run("vale", "--no-global", "--config=.vale.ini", "--minAlertLevel=warning",
    "--output=JSON", ...paths));
  const records = run("seikika", "connector", "records", "--portal", ".seikika", "--name", "maintainer-writing")
    .trim().split("\n").map(line => JSON.parse(line).data);
  assert.deepEqual(records.map(record => record.path).sort(), paths.sort());
  for (const { path, findings } of records) {
    assert.doesNotMatch(readFileSync(path, "utf8"), /(?:<!--|\{\/\*)\s*vale\s/i,
      path + ": keep exceptions in a tested style rule, outside the prose");
    const expected = (alerts[path] ?? []).map(a => [a.Check, a.Line, a.Severity, a.Message]);
    assert.deepEqual(findings.map(f => [f.ruleId, f.line, f.severity, f.message]).sort(), expected.sort(), path);
  }
  console.log("Verified Vale findings on", paths.length, "portal files.");
  checkRatchet(paths);
}

// Use the actual scorecard in isolation so the test never writes the checkout baseline.
function checkRatchet(paths) {
  const cwd = mkdtempSync(join(tmpdir(), "writing-"));
  try {
    for (const path of [".vale.ini", ".vale", ".seikika/standards/writing.yaml"]) {
      cpSync(path, join(cwd, path), { recursive: true });
    }
    writeFileSync(join(cwd, ".seikika/seikika.yaml"), `apiVersion: seikika.com/v1alpha1
portal: {name: trial, title: Writing, owner: group:maintainers, seikika: "0.1"}
tracks: [{name: docs, title: Docs, owner: group:maintainers}]
include: [standards/writing.yaml]
`);
    function check(draft, flag, status, diagnostic) {
      writeFileSync(join(cwd, "README.md"), draft);
      const result = spawnSync("seikika", ["report", ".seikika", "--baseline", "results.json", flag],
        { cwd, encoding: "utf8" });
      assert.equal(result.status, status, result.stderr + result.stdout);
      if (diagnostic) assert.match(result.stdout, diagnostic);
    }
    check("Simply run it.", "--update", 0);
    check("\n\nSimply run it.", "--ci", 0);
    check("Read S4S.", "--ci", 1, /Readers.Shorthand/);
    check("Simply run it. Simply repeat.", "--ci", 1, /Readers.Ease/);
    check("Run it.", "--update", 0);
    check("Simply run it.", "--ci", 1, /Readers.Ease/);
    writeFileSync(join(cwd, "AGENTS.md"), "You should run the tests.");
    check("Run it.", "--ci", 1, /Agents.Instructions/);

    // Vale omits clean paths from JSON. Plant a defect at each enrolled path
    // to catch a silent gap between the config and the runner's file globs.
    for (const path of paths) {
      mkdirSync(join(cwd, dirname(path)), { recursive: true });
      writeFileSync(join(cwd, path), "[Click here](guide.md)");
    }
    const result = spawnSync("vale", ["--no-global", "--config=.vale.ini", "--output=JSON", "."],
      { cwd, encoding: "utf8", maxBuffer: 16 << 20 });
    assert.equal(result.status, 1, result.stderr);
    assert.deepEqual(Object.keys(JSON.parse(result.stdout)).sort(), paths);
  } finally {
    rmSync(cwd, { recursive: true, force: true });
  }
}
