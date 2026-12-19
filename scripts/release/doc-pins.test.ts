import assert from "node:assert/strict";
import test from "node:test";
import { refresh } from "./doc-pins.ts";

test("example pins follow the peeled release commit together", () => {
  const before = { version: "1.0.0", sha: "a".repeat(40) };
  const after = { version: "1.1.0", sha: "b".repeat(40) };
  const example = ({sha, version}: typeof before) =>
    `uses: seikika/seikika/actions/report@${sha} # v${version}
[Install Seikika](/start/install/) ${version}. [v${version} source](https://github.com/seikika/seikika/tree/v${version})
portal: {name: org, seikika: "${version.split(".").slice(0, 2).join(".")}"}
other: "1.0"
github:seikika/seikika/packages/shell@v${version}
ghcr.io/seikika/seikika:${version}
Version 1.0.0 added support for Ruff 1.0.0. Use ruff==1.0.0.
Seikika 1.0.01 and Seikika 1.0.0-rc1.`;
  const updated = refresh(example(before), before, after);
  assert.equal(updated, example(after));
  assert.equal(refresh(updated, before, after), updated);
  assert.throws(() => refresh(example(before), {...before, sha: after.sha}, after), /disagrees/);
});
