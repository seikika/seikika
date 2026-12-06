import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { appendFileSync, createReadStream } from "node:fs";
import { join } from "node:path";

type Archives = Record<string, { version: string; sha256: string }>;

// Cargo strips path-only dev-dependencies when it normalizes the archive.
// Read the packaged manifest so the plan uses the same edges as cargo publish.
const packagedDependencies = `
import json, sys, tarfile, tomllib

with tarfile.open(sys.argv[1], "r:gz") as archive:
    manifest = tomllib.loads(archive.extractfile(sys.argv[2]).read().decode())

names = set()
for scope in (manifest, *manifest.get("target", {}).values()):
    for section in ("dependencies", "build-dependencies", "dev-dependencies"):
        for alias, spec in scope.get(section, {}).items():
            if isinstance(spec, dict):
                if "registry-index" not in spec:
                    names.add(spec.get("package", alias))
            else:
                names.add(alias)
print(json.dumps(sorted(names)))
`;

async function workspaceArchives() {
  const metadata = JSON.parse(
    execFileSync(
      "cargo",
      ["metadata", "--no-deps", "--format-version", "1", "--locked"],
      { encoding: "utf8" },
    ),
  );
  const archives: Archives = {};
  const dependencies = new Map<string, string[]>();
  for (const pkg of metadata.packages) {
    if (pkg.publish?.length === 0) continue;
    const file = join(
      metadata.target_directory,
      "package",
      pkg.name + "-" + pkg.version + ".crate",
    );
    const hash = createHash("sha256");
    for await (const block of createReadStream(file)) hash.update(block);
    archives[pkg.name] = { version: pkg.version, sha256: hash.digest("hex") };
    dependencies.set(
      pkg.name,
      JSON.parse(execFileSync("python3", [
        "-c", packagedDependencies, file, `${pkg.name}-${pkg.version}/Cargo.toml`,
      ], { encoding: "utf8" })),
    );
  }
  return { archives, dependencies };
}
function pendingPackages(archives: Archives) {
  const pending: string[] = [];
  const firstUploads: string[] = [];
  for (const [name, expected] of Object.entries(archives)) {
    if (!/^[a-z][a-z0-9_-]*$/i.test(name))
      throw Error("invalid package name " + name);
    const lower = name.toLowerCase();
    const prefix =
      lower.length < 3
        ? String(lower.length)
        : lower.length === 3
          ? "3/" + lower[0]
          : lower.slice(0, 2) + "/" + lower.slice(2, 4);
    const response = execFileSync(
      "curl",
      [
        "--silent",
        "--show-error",
        "--retry",
        "3",
        "--max-time",
        "20",
        "--write-out",
        "\n%{http_code}",
        "https://index.crates.io/" + prefix + "/" + lower,
      ],
      { encoding: "utf8" },
    );
    const end = response.lastIndexOf("\n");
    const status = response.slice(end + 1);
    if (status !== "200" && status !== "404")
      throw Error("crates.io index returned HTTP " + status + " for " + name);
    const records =
      status === "404"
        ? []
        : response
            .slice(0, end)
            .trim()
            .split("\n")
            .map((s) => JSON.parse(s));
    if (records.some((record) => record.name !== name))
      throw Error("invalid crates.io index for " + name);
    const matches = records.filter(
      (record) => record.vers === expected.version,
    );
    if (status === "404") firstUploads.push(name);
    else if (!matches.length) pending.push(name);
    else if (
      matches.length !== 1 ||
      matches[0].yanked !== false ||
      matches[0].cksum !== expected.sha256
    )
      throw Error(
        name +
          "@" +
          expected.version +
          " is yanked or differs from the verified archive",
      );
  }
  return { pending, firstUploads };
}
if (process.argv[2] === "plan") {
  const { archives, dependencies } = await workspaceArchives();
  const version = archives["seikika-cli"]?.version;
  if (!/^\d+\.\d+\.\d+$/.test(version))
    throw Error("unexpected release version " + version);
  const { pending, firstUploads } = pendingPackages(archives);
  // Wait for owner uploads before publishing any crate that still needs one.
  const unavailable = new Set(firstUploads);
  let previousSize = 0;
  while (previousSize !== unavailable.size) {
    previousSize = unavailable.size;
    for (const name of pending) {
      if (dependencies.get(name)?.some((dependency) => unavailable.has(dependency))) {
        unavailable.add(name);
      }
    }
  }
  const deferred = pending.filter((name) => unavailable.has(name));
  const packages = pending.filter((name) => !unavailable.has(name))
    .map((name) => "--package " + name).join(" ");
  appendFileSync(
    process.env.GITHUB_OUTPUT!,
    "version=" +
      version +
      "\npackages=" +
      packages +
      "\nfirst_uploads=" +
      firstUploads.join(" ") +
      "\ndeferred=" +
      deferred.join(" ") +
      "\narchives=" +
      JSON.stringify(archives) +
      "\n",
  );
} else if (process.argv[2] === "verify") {
  const archives: Archives = JSON.parse(process.env.RELEASE_ARCHIVES!);
  if (!archives["seikika-cli"])
    throw Error("missing verified workspace archives");
  const { pending, firstUploads } = pendingPackages(archives);
  const missing = [...pending, ...firstUploads];
  if (missing.length)
    throw Error(
      "release versions absent from crates.io: " + missing.join(", "),
    );
  console.log(
    "Matched all " +
      Object.keys(archives).length +
      " published crate checksums",
  );
} else throw Error("expected plan or verify");
