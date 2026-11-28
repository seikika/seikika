import { execFileSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const localCli = resolve(root, "../../target/debug/seikika");
const cli =
  process.env.SEIKIKA_BIN || (existsSync(localCli) ? localCli : "seikika");
const standards = JSON.parse(
  readFileSync(join(root, "src/data/standards.json"), "utf8"),
);
const ids = new Set(standards.map((standard) => standard.id));
if (ids.size !== standards.length || ids.size === 0) {
  throw new Error("Expected a nonempty catalog with unique standard IDs.");
}

// Both the test portal and real catalog use this manifest. Only the input records change.
const fixturePortal = join(root, "scoring");
const temporaryPortal = mkdtempSync(join(tmpdir(), "gsbs-standards-"));
const generated = join(root, ".generated");
mkdirSync(generated, { recursive: true });
const staging = mkdtempSync(join(generated, "scores-"));
try {
  execFileSync(cli, ["validate", fixturePortal], { stdio: "inherit" });
  execFileSync(cli, ["test", fixturePortal], { stdio: "inherit" });
  for (const filename of ["seikika.yaml", "standards.test.yaml"]) {
    copyFileSync(
      join(fixturePortal, filename),
      join(temporaryPortal, filename),
    );
  }
  const records = standards.map(
    ({ id, standard, languages, source, prompt, command, package: pkg }) =>
      JSON.stringify({
        type: "record",
        kind: "standard",
        externalId: "standard:" + id,
        data: {
          id,
          standard,
          languages,
          source,
          prompt,
          command: command ?? "",
          packageName: pkg?.name ?? "",
          packageSource: pkg?.source ?? "",
          packageInstall: pkg?.install ?? "",
        },
      }),
  );
  mkdirSync(join(temporaryPortal, "fixtures"));
  writeFileSync(
    join(temporaryPortal, "fixtures/catalog.ndjson"),
    records.join("\n") + "\n",
  );
  execFileSync(cli, ["validate", temporaryPortal], { stdio: "inherit" });
  execFileSync(cli, ["derive", temporaryPortal, "--out", temporaryPortal], {
    stdio: "inherit",
  });
  const results = JSON.parse(
    readFileSync(join(temporaryPortal, "expected/scorecards.json"), "utf8"),
  ).adoption;
  for (const id of ids) {
    const rules = Object.values(results?.["standard:" + id]?.rules ?? {});
    if (
      rules.length !== 5 ||
      rules.some((outcome) => !["pass", "fail"].includes(outcome))
    ) {
      throw new Error("Missing or inconclusive Seikika score for " + id);
    }
  }
  const stagedScores = join(staging, "scores.json");
  writeFileSync(stagedScores, JSON.stringify(results, null, 2) + "\n");
  renameSync(stagedScores, join(generated, "scores.json"));
} finally {
  rmSync(temporaryPortal, { recursive: true, force: true });
  rmSync(staging, { recursive: true, force: true });
}
