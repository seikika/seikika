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
const sitemap = await read("/sitemap.xml");
const robots = await read("/robots.txt");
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
  assert.ok(
    (await read(record.links.html + "index.html")).includes(
      record.links.markdown,
    ),
  );
}
console.log(
  `Verified discovery, Markdown alternates and skill integrity for ${index.skills.length} standards.`,
);
