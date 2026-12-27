import { cp, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { parse, stringify } from "yaml";

/** Make an independent reference portal with three native catalog fields and fixture values, and a
 * GitHubApp page that places a version 2 block. */
export async function createFixture(directory = tmpdir()) {
  const portal = await mkdtemp(join(directory, "catalog-extension-portal-"));
  await cp(new URL("../reference-portal/", import.meta.url), portal, { recursive: true });
  const manifest = join(portal, "seikika.yaml");
  const native = join(portal, "fixtures/native.json");
  const model = parse(await readFile(manifest, "utf8"));
  const records = JSON.parse(await readFile(native, "utf8"));
  const kind = model.kinds.find(item => item.name === "Repository");
  const times = { releasedAt: "2024-03-10T07:00:00Z", nextReviewAt: "2024-11-03T06:30:00Z", observedAt: "2024-02-29T23:30:00Z" };
  for (const [field, value] of Object.entries(times)) {
    kind.fields[field] = { type: "string" };
    kind.sources.fields[field] = ["native"];
    for (const repo of ["payments-api", "checkout-web"]) {
      records.push({
        entity: "repository:" + repo, field, value: repo === "checkout-web" && field === "releasedAt" ? "pending" : value,
        revision: 1, author: "user:dave", at: "2024-03-10T07:01:00Z", reason: "Catalog UI example",
      });
    }
  }
  // Version 2: the GitHubApp page places the example's React block in a new section; its `text`
  // is evaluated by the core, so agents read it in MCP's Markdown as well.
  model.kinds.find(item => item.name === "GitHubApp").display = {
    page: {
      sections: [{
        id: "permissions", after: "what", question: "What may this app do?",
        blocks: [{ "example/permission-list": { text: "${entity.slug} asks for these permissions." } }],
      }],
    },
  };
  // The portal's own arrangement, which works for a kind that a package defines too.
  model.display = { ...model.display, pages: { GitHubApp: { sections: [{
    id: "for-you", after: "permissions", question: "What is there for you?",
    blocks: [{ "example/reader-note": { reader: "user:alice", text: "Alice looks after this app." } }],
  }] } } };
  await writeFile(manifest, stringify(model));
  await writeFile(native, JSON.stringify(records));
  return portal;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) console.log(await createFixture());
