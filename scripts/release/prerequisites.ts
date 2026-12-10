// Read-only evidence adapters for release identities hosted by this repository.
export type Identity = {
  kind: "pypi" | "npm" | "crate" | "tag" | "archives";
  name: string;
  version: string;
};
export type Candidate = {
  artifacts: string[];
  prerequisites: { from: string; to: string }[];
  identities: Record<string, Identity>;
};
type Fetch = typeof fetch;
export async function available(identity: Identity, request: Fetch = fetch) {
  const { kind, name, version } = identity;
  if (!/^\d+\.\d+\.\d+$/.test(version))
    throw Error("invalid release version: " + version);
  const repo = "https://api.github.com/repos/seikika/seikika";
  const ref = "v" + version;
  const urls = {
    npm:
      "https://registry.npmjs.org/" + encodeURIComponent(name) + "/" + version,
    pypi: "https://pypi.org/pypi/" + encodeURIComponent(name) + "/" + version + "/json",
    crate:
      "https://crates.io/api/v1/crates/" +
      encodeURIComponent(name) +
      "/" +
      version,
    tag: repo + "/git/ref/tags/" + ref,
    archives: repo + "/releases/tags/" + ref,
  };
  if (!Object.hasOwn(urls, kind))
    throw Error("unknown publication provider: " + kind);
  const response = await request(urls[kind], {
    signal: AbortSignal.timeout(20000),
  });
  if (response.status === 404) return false;
  if (!response.ok)
    throw Error(kind + " returned " + response.status + " for " + name);
  const item = await response.json();
  let valid: boolean;
  switch (kind) {
    case "npm":
      valid =
        item.name === name &&
        item.version === version &&
        /^sha512-[A-Za-z0-9+/]+=*$/.test(item.dist?.integrity ?? "");
      break;
    case "pypi":
      valid =
        item.info?.name === name && item.info.version === version &&
        Array.isArray(item.urls) && ["sdist", "bdist_wheel"].every(type =>
          item.urls.some((file: { packagetype: string; yanked: boolean; digests?: { sha256?: string } }) =>
            file.packagetype === type && file.yanked === false && /^[0-9a-f]{64}$/.test(file.digests?.sha256 ?? "")));
      break;
    case "crate":
      valid =
        item.version?.crate === name &&
        item.version.num === version &&
        item.version.yanked === false &&
        /^[0-9a-f]{64}$/.test(item.version.checksum);
      break;
    case "tag":
      valid =
        item.ref === "refs/tags/" + ref &&
        /^[0-9a-f]{40}$/.test(item.object?.sha);
      break;
    case "archives":
      valid =
        item.tag_name === ref &&
        item.draft === false &&
        Array.isArray(item.assets) &&
        item.assets.some(
          (asset: { name: string; state: string; digest?: string }) =>
            asset.name.startsWith("seikika-cli-") &&
            /\.(zip|tar\.xz)$/.test(asset.name) &&
            asset.state === "uploaded" &&
            /^sha256:[0-9a-f]{64}$/.test(asset.digest ?? ""),
        );
      break;
  }
  if (!valid)
    throw Error("unexpected publication evidence for " + name + " " + version);
  return true;
}

// Retry only an absent identity. Transport errors and contradictory evidence
// fail immediately so a human can investigate. Tests inject the clock.
export async function waitForAvailability(
  check: () => Promise<boolean>,
  budgetMs = 40 * 60_000,
  pause = (ms: number) => new Promise<void>((r) => setTimeout(r, ms)),
  now = Date.now,
) {
  const end = now() + budgetMs;
  while (!(await check())) {
    const left = end - now();
    if (left <= 0) return false;
    await pause(Math.min(left, 30_000));
  }
  return true;
}

export async function externalPrerequisites(
  plan: Candidate,
  consumers: Set<string>,
  local: Set<string>,
  verify: (identity: Identity) => Promise<boolean> = (id) =>
    waitForAvailability(() => available(id)),
) {
  const needed = new Set(
    plan.prerequisites
      .filter((e) => consumers.has(e.to) && !local.has(e.from))
      .map((e) => e.from),
  );
  for (const name of needed) {
    const identity = plan.identities[name];
    if (!identity) throw Error("no publication evidence adapter for " + name);
    if (!(await verify(identity)))
      throw Error(
        "waiting for " +
          name +
          " " +
          identity.version +
          "; retry after publication",
      );
  }
}
