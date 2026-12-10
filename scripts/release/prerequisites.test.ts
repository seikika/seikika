import test from "node:test";
import assert from "node:assert/strict";
import {
  available,
  externalPrerequisites,
  waitForAvailability,
} from "./prerequisites.ts";
import type { Identity } from "./prerequisites.ts";

test("remote adapters distinguish an unavailable exact version from conflicting evidence", async () => {
  const sha = "1".repeat(64);
  for (const [kind, item] of Object.entries({
    npm: { name: "p", version: "1.0.0", dist: { integrity: "sha512-YQ==" } },
    pypi: { info: { name: "p", version: "1.0.0" }, urls: ["sdist", "bdist_wheel"].map(packagetype =>
      ({packagetype, yanked: false, digests: {sha256: sha}})) },
    crate: {
      version: { crate: "p", num: "1.0.0", yanked: false, checksum: sha },
    },
    tag: { ref: "refs/tags/v1.0.0", object: { sha: "a".repeat(40) } },
    archives: {
      tag_name: "v1.0.0",
      draft: false,
      assets: [
        {
          name: "seikika-cli-linux.tar.xz",
          state: "uploaded",
          digest: "sha256:" + sha,
        },
      ],
    },
  })) {
    const identity: Identity = {
      kind: kind as Identity["kind"],
      name: "p",
      version: "1.0.0",
    };
    assert.ok(await available(identity, async () => Response.json(item)));
    assert.equal(
      await available(
        identity,
        async () => new Response(null, { status: 404 }),
      ),
      false,
    );
    await assert.rejects(
      available(identity, async () => Response.json({})),
      /unexpected publication/,
    );
    await assert.rejects(
      available(identity, async () => new Response(null, { status: 403 })),
      /403/,
    );
  }
});

test("a Rust publisher requires external prerequisites without rechecking its own members", async () => {
  const identity: Identity = {
    name: "@example/cli",
    kind: "npm",
    version: "3.1.0",
  };
  const plan = {
    artifacts: ["crate"],
    prerequisites: [
      { from: "registry", to: "crate" },
      { from: "sdk", to: "crate" },
    ],
    identities: { registry: identity },
  };
  const local = new Set(["sdk", "crate"]);
  const seen: string[] = [];
  await externalPrerequisites(plan, new Set(["crate"]), local, async (id) => {
    seen.push(id.name + "@" + id.version);
    return true;
  });
  assert.deepEqual(seen, ["@example/cli@3.1.0"]);
  await assert.rejects(
    externalPrerequisites(plan, local, local, async () => false),
    /retry after publication/,
  );
});

test("producer lag is retried within budget and conflicts fail immediately", async () => {
  let time = 0,
    calls = 0;
  const pause = async (ms: number) => {
    time += ms;
  };
  assert.ok(
    await waitForAvailability(
      async () => ++calls === 3,
      60000,
      pause,
      () => time,
    ),
  );
  assert.equal(time, 60000);
  assert.equal(
    await waitForAvailability(
      async () => false,
      1000,
      pause,
      () => time,
    ),
    false,
  );
  await assert.rejects(
    waitForAvailability(
      async () => {
        throw Error("conflict");
      },
      1000,
      pause,
      () => time,
    ),
    /conflict/,
  );
  assert.equal(time, 61000);
});
