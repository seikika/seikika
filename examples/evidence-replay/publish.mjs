// A trusted coordinator publishes two simulated CI measurements into a new directory.
import { createHash } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const directory = process.argv[2];
if (!directory) throw new Error("Pass a new output directory");
mkdirSync(directory, { mode: 0o700 });

function write(path, data) {
  const bytes = JSON.stringify(data, null, 2) + "\n";
  writeFileSync(join(directory, path), bytes, { flag: "wx", mode: 0o600 });
  return createHash("sha256").update(bytes).digest("hex");
}

const scope = { subject: "example/revision-1", task: "rust-lines/v1" };
function receipt(name, linePercent) {
  const path = name + ".json";
  const identity = { producer: "coverage", attempt: "run-1/" + name };
  const sha256 = write(path, {
    format: "seikika-evidence/v1",
    ...scope,
    ...identity,
    status: "completed",
    observedAt: new Date().toISOString().replace(/\.\d{3}Z$/, "Z"),
    records: [{
      type: "record",
      kind: "crate-coverage",
      externalId: "crate:" + name,
      data: { name, linePercent },
    }],
  });
  return { path, ...identity, sha256 };
}

// The expected crates come from the build matrix, independently of which jobs returned.
const source = {
  ...scope,
  connector: "rust-coverage",
  component: ".",
  maxAgeSeconds: 600,
  expected: { "crate-coverage": ["crate:api", "crate:worker"] },
  parts: [receipt("api", 100), receipt("worker", 75)],
};
console.log(write("plan.json", {
  format: "seikika-evidence-plan/v1",
  mode: "only",
  portal: "demo",
  sources: [source],
}));
