// Verify the public discovery path and the bytes an installer will actually receive.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";

const dist = new URL("../dist/", import.meta.url);
const read = (path) => readFile(new URL(path.slice(1), dist), "utf8");
const catalog = JSON.parse(await read("/catalog.json"));
const index = JSON.parse(await read("/.well-known/agent-skills/index.json"));
const llms = await read("/llms.txt");
const overview = await read("/index.md");
const directory = await read("/index.html");

function verifyHtmlScore(html, record) {
  const tag = html.match(
    new RegExp('<[^>]*data-score-for="' + record.id + '"[^>]*>'),
  )?.[0];
  assert.ok(tag, "Missing HTML score for " + record.id);
  assert.ok(tag.includes(`data-verified="${record.score.passed}"`), record.id);
  assert.ok(tag.includes(`data-total="${record.score.total}"`), record.id);
}
const sitemap = await read("/sitemap.xml");
const robots = await read("/robots.txt");
assert.equal(catalog.version, 2);
assert.equal(catalog.rubric.version, 1);
assert.equal(catalog.rubric.dimensions.length, 8);
assert.ok(catalog.standards.length > 0);
assert.deepEqual(
  index.skills.map((skill) => skill.name),
  catalog.standards.map((record) => record.id),
);
assert.equal(
  index.$schema,
  "https://schemas.agentskills.io/discovery/0.2.0/schema.json",
);
assert.match(robots, /Sitemap: https?:\/\/\S+\/sitemap\.xml/);
for (const resource of [
  "/catalog.json",
  "/index.md",
  "/.well-known/agent-skills/index.json",
]) {
  assert.ok(
    llms.includes(`](${resource})`),
    `Undiscoverable resource ${resource}`,
  );
}
for (const [i, record] of catalog.standards.entries()) {
  const skill = index.skills[i];
  assert.equal(skill.type, "skill-md");
  assert.equal(skill.url, record.links.skill);
  const body = await read(skill.url);
  assert.equal(
    skill.digest,
    "sha256:" + createHash("sha256").update(body).digest("hex"),
    skill.name,
  );
  assert.ok(
    body.startsWith(
      `---\nname: ${record.id}\ndescription: ${JSON.stringify(skill.description)}\n---\n`,
    ),
  );
  const guide = await read(record.links.markdown);
  assert.ok(guide.includes(record.prompt));
  const score = record.score;
  assert.deepEqual(
    score.rules.map((rule) => rule.id),
    catalog.rubric.dimensions.map((d) => d.id),
  );
  assert.equal(score.total, catalog.rubric.dimensions.length);
  assert.equal(score.rubricVersion, catalog.rubric.version);
  assert.equal(score.unknown + score.contrary + score.passed, score.total);
  assert.equal(
    score.passed,
    score.rules.filter((rule) => rule.status === "verified").length,
  );
  assert.ok(guide.includes(`${score.passed}/${score.total} verified`));
  for (const rule of score.rules) {
    assert.equal(rule.passed, rule.status === "verified");
    assert.ok(guide.includes(`**${rule.label}** (${rule.status})`));
    assert.ok(guide.includes(rule.evidence));
    if (rule.source || rule.status !== "unknown") {
      assert.ok(rule.source.startsWith("https://"));
      assert.ok(guide.includes(rule.source));
      assert.match(rule.reviewedOn, /^\d{4}-\d{2}-\d{2}$/);
      assert.ok(rule.reviewedOn <= catalog.reviewedOn);
      assert.ok(guide.includes("Reviewed " + rule.reviewedOn));
    }
  }
  const guidance = score.rules.find((rule) => rule.id === "guidance");
  if (guidance?.passed) {
    assert.ok(body.includes(guidance.evidence), record.id);
    assert.ok(body.includes(guidance.source), record.id);
  }
  if (record.package) {
    for (const document of [guide, body]) {
      assert.ok(document.includes(record.package.install), record.id);
      assert.ok(
        !document.includes("```sh\n" + record.package.install),
        record.id,
      );
    }
  }
  assert.ok(overview.includes(`](${record.links.markdown})`));
  assert.ok(sitemap.includes(`${record.links.html}</loc>`));
  const detail = await read(record.links.html + "index.html");
  assert.ok(detail.includes(record.links.markdown));
  for (const rule of score.rules) {
    if (rule.status === "unknown") {
      assert.ok(detail.includes(rule.question), record.id);
      const issue = new URL(rule.contributionUrl);
      assert.equal(issue.pathname, "/seikika/seikika/issues/new");
      assert.ok(issue.searchParams.get("body").includes(rule.question));
      assert.ok(guide.includes(rule.contributionUrl));
    }
    if (rule.kind === "Fixture replay" && new URL(rule.source).hostname === "goodstandardbadstandard.com") {
      const path = new URL(rule.source).pathname;
      const page = await read(path + "index.html");
      assert.ok(page.includes(path + "fixture.md"));
      assert.ok((await read(path + "fixture.md")).startsWith("# "));
    }
  }
  verifyHtmlScore(detail, record);
  verifyHtmlScore(directory, record);
}
console.log(
  `Verified score consistency, discovery, Markdown alternates and skill integrity for ${index.skills.length} standards.`,
);
