import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { appendFileSync, createReadStream } from "node:fs";
import { join } from "node:path";

type Archives = Record<string, { version: string; sha256: string }>;
async function workspaceArchives(): Promise<Archives> {
  const metadata = JSON.parse(
    execFileSync(
      "cargo",
      ["metadata", "--no-deps", "--format-version", "1", "--locked"],
      { encoding: "utf8" },
    ),
  );
  const archives: Archives = {};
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
  }
  return archives;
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
  const archives = await workspaceArchives();
  const version = archives["seikika-cli"]?.version;
  if (!/^\d+\.\d+\.\d+$/.test(version))
    throw Error("unexpected release version " + version);
  const { pending, firstUploads } = pendingPackages(archives);
  const packages = pending.map((name) => "--package " + name).join(" ");
  appendFileSync(
    process.env.GITHUB_OUTPUT!,
    "version=" +
      version +
      "\npackages=" +
      packages +
      "\nfirst_uploads=" +
      firstUploads.join(" ") +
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
