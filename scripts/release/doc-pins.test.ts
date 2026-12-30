import assert from "node:assert/strict";
import test from "node:test";
import { refresh, refreshMaintainer } from "./doc-pins.ts";

test("example pins follow the peeled release commit together", () => {
  const before = { version: "1.0.0", sha: "a".repeat(40) };
  const after = { version: "1.1.0", sha: "b".repeat(40) };
  const example = ({sha, version}: typeof before) =>
    `uses: seikika/seikika/actions/report@${sha} # v${version}
[Install Seikika](/start/install/) ${version}. [v${version} source](https://github.com/seikika/seikika/tree/v${version})
portal: {name: org, seikika: "${version.split(".").slice(0, 2).join(".")}"}
other: "1.0"
      tool: ruff
      version: "1.0.0"
github:seikika/seikika/packages/shell@v${version}
ghcr.io/seikika/seikika:${version}
cargo install --locked "seikika-$app@${version}" # the CLI prints ${version}
[the v${version} source](https://github.com/seikika/seikika/tree/v${version})
Version 1.0.0 added support for Ruff 1.0.0. Use ruff==1.0.0.
Seikika 1.0.01 and Seikika 1.0.0-rc1.`;
  const updated = refresh(example(before), before, after);
  assert.equal(updated, example(after));
  assert.equal(refresh(updated, before, after), updated);
  assert.throws(() => refresh(example(before), {...before, sha: after.sha}, after), /disagrees/);
});

test("only literal versions match, even for callers outside the CLI", () => {
  const target = { version: "2.0.0", sha: "d".repeat(40) };
  const text = 'Seikika 1.1.0 and seikika: "1.1"';
  assert.equal(refresh(text, { version: "1.[01].0", sha: "" }, target), text);
  const line = "uses: seikika/seikika/actions/report@" + "a".repeat(40) + " # v1.1.10";
  assert.equal(refresh(line, { version: "1.1.1", sha: "" }, target), line);
});

test("maintainer binaries and connector source move together", () => {
  const before = { version: "0.20.0", sha: "a".repeat(40) };
  const after = { version: "0.21.0", sha: "b".repeat(40) };
  const config = ({version, sha}: typeof before) =>
    `seikika_release = "${version}"\nseikika_commit = "${sha}"\nother = "0.20.0"`;
  assert.equal(refreshMaintainer(config(before), before, after), config(after));
  assert.throws(() => refreshMaintainer(config(before), {...before, sha: after.sha}, after));
});
