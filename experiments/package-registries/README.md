# Package registries: npm and OCI next to git

**Superseded in part (2026-12-08).** `oci://` packages and `SEIKIKA_PACKAGE_MIRROR` are now built
([D01M9A9DSE75H37K5HM2RZZVMW4](../../docs/decisions/D01M9A9DSE75H37K5HM2RZZVMW4.md)). This record
describes the binary before that change: its `today-unsupported` check no longer holds for `oci://`.
The maintained, CI-run check is [examples/package-registries](../../examples/package-registries/README.md).

**Question.** What would it take for Seikika *standards packages* (the data in `packages/`, such as
`meta-scoring`) to be distributed through an npm registry or an OCI ("Docker") registry, in addition
to a directory and a `github:` spec, and what are the pros, cons and gaps? It's about the packages,
not Seikika's or the connectors' binaries (D90).

**Layer and scope.** The package author SDLC (*distribute*) and the operator SDLC (*adopt*). This is
about the **box**: carrying, pinning and distributing a package. No tool's behaviour changes.
D89 decided git first with an OCI mirror on the same digest
([packages.md](../../docs/design/packages.md) §4). Only directories and git are built. This
experiment tests the parts that aren't built, and the reason D89 gave for rejecting npm.

## 1. Conclusion

**Both registries can carry a standards package byte for byte, and the `seikika.lock` pin Seikika
already writes for git packages verifies a copy from either.** That pin is a hash over the package's
files, not an archive hash. So the same pin covers git, OCI and npm (after dropping npm's
`package.json` wrapper). All 28 checks passed against private, authenticated registries on
localhost (`results.json`).

| | git (built) | OCI registry | npm registry |
|---|---|---|---|
| **Works today, no Seikika change** (tier 0) | yes: `github:` spec | yes: `oras pull`, untar, `include:` the directory | yes: `npm install`, `include: node_modules/@scope/name` |
| **Seikika lock pin covers it** | yes | yes, the same hash as git | yes, the same hash once `package.json` is dropped |
| **Native fetch needs Node, oras or Docker?** | git | **no**: about 110 lines of stdlib HTTP in the prototype, auth included | **no**: about 45 lines. This refutes D89's reason for R3 ("Node for every consumer") |
| **Private access** | repository permissions | registry permissions (htpasswd here; Bearer on GHCR, Harbor and ECR) | scope permissions with a token from `.npmrc` |
| **Versions immutable?** | tags can move; the lock catches it | **no**: tags move. A digest is immutable | on npmjs.org, yes. A private registry can allow unpublish and reuse; Verdaccio did |
| **Mirrors and air gap** | clone the repository | **best**: `oras cp -r` keeps the digest and the attestations. D89's mirror verifies against the existing git pin | uplink or proxy caches. Not exercised |
| **Provenance** | immutable releases plus attestations | attestations as referrers. CNCF Distribution 3.0 has no referrers API, so oras falls back to a tag | npm provenance is generated for npmjs.org from supported CI (secondary). Not tested against a private registry |
| **Discovery** | GitHub search and topics | `_catalog` lists repositories only, and hosted registries often disable it | search by text, then filter by keyword in the client. Verdaccio ignores `keywords:` |
| **Runs code on install** | no | no | **yes**: `npm install` ran a package's `postinstall`. The resolver runs nothing |

**Recommendation (proposed, not decided).**
1. **OCI: build it, in two steps.**
   1. First, as D89's mirror (`SEIKIKA_PACKAGE_MIRROR`): it needs no new identity and no lock change,
      and the experiment shows it works against the pins operators already have.
   2. Then add `oci://` as a package identity, for organizations whose standards live in
      Artifactory, Harbor or ECR rather than on a git host.
2. **npm: document tier 0 and don't build a native `npm:` spec yet.** The cost was never Node. It is:
   - a second identity, `package.json`, that duplicates the name and version;
   - lifecycle scripts in tier 0;
   - registries that allow version reuse;
   - weak keyword search.

   Revisit when an adopter's only internal registry is npm, or when TypeScript-builder users want
   their standards in `package.json`.
3. **Amend D89 wording:** the lock pins a hash over the package's files, not "archive SHA-256", and
   that is what makes one pin work across transports (§4, gap G1).

## 2. Setup

Everything runs on `127.0.0.1`. After the tools are installed, nothing is fetched from the network.

| Piece | Stands in for | Version |
|---|---|---|
| [Verdaccio](https://verdaccio.org) with htpasswd auth, no uplink, scope `@seikika-poc` restricted to authenticated users | a private npm registry (Artifactory npm, GitHub Packages, a private npmjs.org scope) | 6.11.4 |
| [CNCF Distribution](https://distribution.github.io/distribution/) `registry`, htpasswd auth | a private OCI registry (Harbor, Artifactory, ECR, GHCR) | 3.0.0 |
| a second Distribution `registry`, open | an internal or air-gapped mirror | 3.0.0 |
| [oras](https://oras.land) | the author's OCI client (push, attach, cp) | 1.3.0 |
| npm | the author's npm client, and a tier 0 consumer | 10.9.9 on Node 22.23.5 |
| a bare git repository behind `SEIKIKA_GIT_URL=file://…` | GitHub | git 2.43.0 |
| `resolve.py` (stdlib only, run with `PATH=/usr/bin:/bin`: no node, npm or oras) | a native resolver in the `seikika` binary (tier 1) | Python 3.13 |
| `target/debug/seikika` | the consumer's Seikika | 0.7.0 at `f5e7f29` |

No Docker daemon was available in the session, so the registries run as native binaries.

```sh
# Tools (once): Verdaccio from npm, Distribution and oras from source with Go
npm install --prefix "$TOOLS/verdaccio" verdaccio@6.11.4
GOBIN="$TOOLS/bin" go install github.com/distribution/distribution/v3/cmd/registry@v3.0.0
GOBIN="$TOOLS/bin" go install oras.land/oras/cmd/oras@v1.3.0
# Seikika (AGENTS.md, Building), then the experiment (about 15 s)
PATH="$TOOLS/bin:$PATH" python3 experiments/package-registries/run.py --verdaccio-dir "$TOOLS/verdaccio"
```

`run.py` writes `results.json`: tool versions, hashes, digests and timings, plus each check with the
claim and what was observed. It exits 1 if any check fails. `--work DIR --keep` keeps the registries'
storage, the staged packages and every consumer directory.

### What is published

The OCI and npm artifacts carry the same 15 files as the git package. That includes `tests/`, so a
consumer can rerun the package's own tests on the copy it fetched.

| Transport | Artifact | Identity |
|---|---|---|
| git | tag `v0.7.0`; `meta-scoring/` is a subdirectory | `github:poc/standards/meta-scoring@0.7.0` |
| OCI | manifest with `artifactType: application/vnd.seikika.package.v0`. One layer, `application/vnd.seikika.package.layer.v0.tar+gzip`: a deterministic tar.gz with sorted entries, zeroed owners and times, mode 0644 and no gzip timestamp. Annotations give the version, the source and `com.seikika.package.content-hash` | `oci://HOST/seikika-poc/meta-scoring:0.7.0` or `@sha256:…` |
| npm | `npm pack` of the package plus a generated `package.json`: name, version, `keywords: [seikika-package]` and a `seikika` marker | `npm:@seikika-poc/meta-scoring@^0.7.0` |

A synthetic `0.8.0` is published to both registries, so that ranges have something to choose between.

## 3. Results

Every "use" check means the fetched copy passed the package's own `seikika test` (9 passed) and
validated in a consumer portal that includes it with a parameter.

| Check | Result | What it shows |
|---|---|---|
| `git-pin`, `git-use` | pass | baseline: today's `seikika install` pins `b18fa1bf…`, the hash over the package's files |
| `npm-pack-deterministic` | pass | `npm pack` produces the same bytes after every mtime changes (npm 10.9.9; not tested across npm versions) |
| `npm-private`, `oci-private` | pass | anonymous reads get HTTP 401 from both registries |
| `npm-tier0-hash` | pass | `npm install` adds exactly one file, `package.json`. Without it, the hash is git's |
| `npm-tier0-use`, `oci-tier0-use` | pass | **tier 0 works today**: `include: node_modules/@seikika-poc/meta-scoring`, or the untarred `oras pull` |
| `npm-install-runs-scripts` | pass | `npm install` of a "data" package ran its `postinstall` (a marker file appeared). The resolver reported the script and ran nothing |
| `oci-archive-deterministic` | pass | the experiment's archive writer is reproducible: `7cc50785…` both times |
| `oras-directory-push-reproducible` | pass (it is **not** reproducible) | `oras push DIR` gave two different digests after an mtime change, so Seikika needs its own archive writer |
| `oci-tier0-hash` | pass | the OCI copy hashes to git's `b18fa1bf…` with no normalisation |
| `oci-referrers` | pass | an in-toto statement attached with `oras attach` was found **through the referrers tag fallback**. Distribution 3.0 answers 404 to the referrers API |
| `tier1-ranges` | pass | `^0.7.0` resolves to 0.7.0 from the npm packument and from OCI `tags/list`; `*` resolves to 0.8.0 |
| `tier1-hashes` | pass | with no node, npm or oras on `PATH`, the resolver checks the npm `sha512` integrity, the OCI manifest and layer digests, and the content-hash annotation. Both copies reproduce `b18fa1bf…`. About 0.15–0.2 s each on localhost |
| `today-unsupported` | pass | today's `seikika install` takes `npm:…` and `oci://…` as directory paths and fails with "No such file or directory" |
| `mirror-same-digest` | pass | `oras cp -r` into the mirror kept the manifest digest and the attestation |
| `mirror-verifies-git-lock` | pass | **D89's mirror works against today's lock.** `github:poc/standards/meta-scoring@0.7.0` was fetched from `oci://MIRROR/poc/standards/meta-scoring:0.7.0` and verified with `--frozen` against the `seikika.lock` written by `seikika install` |
| `mirror-tamper-caught` | pass | the mirror is untrusted: different content under the same tag is refused by the git pin |
| `npm-version-immutable` | pass | republishing 0.7.0 failed with `409 Conflict … this package is already present` |
| `npm-unpublish-reuse` | pass | Verdaccio then allowed `npm unpublish --force` and a republish of 0.7.0 with different content |
| `npm-tamper-caught` | pass | the lock pin refused the reused version |
| `oci-tag-mutable`, `oci-tamper-caught` | pass | pushing over tag 0.7.0 moved it to a new digest. The lock refused it, and the old digest still served the original |
| `discovery` | pass | Verdaccio returns nothing for `keywords:seikika-package`. Text search plus a keyword filter in the client finds the package. OCI `_catalog` lists repositories, the `probe/` scratch repository included |

Sizes: the package is 146 KB on disk; 36.6 KB as the OCI tar.gz and 36.8 KB as the npm tgz.

## 4. Gaps: what native support needs

The gaps are ordered by how much they block. Each names where the change would go.

| # | Gap | Evidence | What it needs |
|---|---|---|---|
| G1 | **The pin is a hash over the package's files, and D89 says "archive SHA-256".** The pin is what makes one lock entry work across transports, but it covers whatever is in the directory: `tests/`, a README, and npm's `package.json` | `npm-tier0-hash`; `seikika vendor` drops `tests/`, so a vendored copy hashes differently (`691f5612…`) from the git copy (`b18fa1bf…`) | A declared content set in `seikika-package.yaml` (for example `files:`, defaulting to everything but transport wrappers), and a decision amending D89's wording. `seikika_model::package::content_hash` |
| G2 | **Spec grammar and cache layout** | `today-unsupported` | `parse_git` becomes a `Source` enum (directory, git, oci, npm). `locate()` gets a cache path per source, such as `packages/oci/HOST/REPO/DIGEST`. The "run `seikika install` for git packages" hint is wrong for the new specs |
| G3 | **Lock entries are strings** (`spec → hash`). Refetching by digest needs the resolved version and the transport digest; ranges need the resolved version | `registry.lock.json` in the prototype records `{contentHash, transport, version, integrity or manifestDigest}` | `seikika-lock/v2`, or accept both a string and an object. `install.rs::install_packages` |
| G4 | **Fetchers and safe unpacking.** `install.rs` unpacks connector archives by running `tar` | `resolve.py` `unpack` refuses links, devices and paths that escape the directory | reqwest is already a dependency. A Rust tar reader (for example `tar` with `flate2`) is a new dependency for `maintainer-dependency` (D74) |
| G5 | **Credentials** | the prototype reads `.npmrc` (scope registry and `_authToken`) and plain `auths` in `$DOCKER_CONFIG/config.json` | Docker credential helpers (`credsStore` and `credHelpers` for ECR, GCR and ACR), and the Bearer token challenge (GHCR, Harbor, Docker Hub). The prototype's Bearer path is **untested**: the local registry only speaks Basic |
| G6 | **An archive writer for authors** | `oras-directory-push-reproducible` | `seikika package pack`, the experiment's `deterministic_tgz` in Rust. Optionally `seikika package publish oci://…`; otherwise document `oras push` with the media types above. Register the media types |
| G7 | **Referrers vary by registry** | `oci-referrers` used the tag fallback | the fetcher tries the referrers API and then the tag schema, as the prototype does. Verifying a signature (cosign, `gh attestation verify`) was **not exercised**: the statement attached here is unsigned |
| G8 | **Mirror naming** | `mirror-verifies-git-lock` used `github:OWNER/REPO/SUBDIR@V` → `MIRROR/owner/repo/subdir:V` | Make the convention part of `SEIKIKA_PACKAGE_MIRROR`. OCI tags can't contain `+`, so semver build metadata needs mangling |
| G9 | **Binaries aren't in the artifact** | the package names `builtin:` connectors and pinned tools; neither is carried | An air-gapped site that mirrors packages still needs connector releases (`SEIKIKA_RELEASES_URL` at an internal mirror) and its tools. An OCI index could carry per-platform connector binaries later (D90) |
| G10 | **Update bots** | not tested: no network to Renovate or Dependabot | Renovate's docker datasource reads OCI tags and its npm datasource reads npm, but neither knows `include:` in `seikika.yaml`, so a regex custom manager is needed. Dependabot only bumps `package.json` (tier 0 npm) |
| G11 | **npm specifics** | `npm-install-runs-scripts`, `npm-unpublish-reuse`, `discovery` | Tier 0 users should install with `--ignore-scripts`. A native `npm:` must ignore `scripts` and require the `seikika` marker in `package.json`. Scope naming (`@org/name`) is a second identity next to `name:` in `seikika-package.yaml` |
| G12 | **Package dependencies** | no package includes another package today | if one ever does, npm's dependency resolution and hoisting would have to be ignored or mirrored. OCI has no dependency model, so Seikika would own it |

## 5. Pros and cons in short

**OCI registry.**
- **Pros:**
  - content addressing is native, and a tag points at a digest;
  - one artifact serves every consumer;
  - registry-to-registry copy keeps digests and attestations, which suits air gaps;
  - enterprises already run these registries;
  - the same registry can later carry connector binaries and the server image;
  - fetching takes a small HTTP client.
- **Cons:**
  - tags are mutable;
  - a second permission system beside the repositories that portals live in;
  - discovery is poor;
  - registries differ on the referrers API and on auth (Basic, Bearer, credential helpers);
  - the author needs `oras` or a Seikika `pack`/`publish`.

**npm registry.**
- **Pros:**
  - the most familiar workflow for JavaScript teams;
  - immutable versions on npmjs.org;
  - native range resolution in the packument, and search;
  - Renovate and Dependabot already bump `package.json`;
  - tier 0 needs no change to Seikika;
  - fetching takes a small HTTP client, not Node.
- **Cons:**
  - a wrapper `package.json` duplicates the identity and changes the content hash;
  - `npm install` runs lifecycle scripts;
  - private registries may allow a version to be reused;
  - provenance is only verified on npmjs.org;
  - keyword search depends on the registry;
  - names need a scope;
  - Renovate deprecated npm-hosted presets for non-JavaScript configuration ([packages.md](../../docs/design/packages.md) §2).

## 6. Limits

- One package (`meta-scoring`), one machine, localhost. Timings are only there to show the fetch is
  cheap, not to compare the transports.
- Hosted registries (GHCR, Harbor, Artifactory, ECR, npmjs.org) and their auth flows weren't
  reached. The Bearer token path is untested.
- No signing or signature verification. The attestation is an unsigned stand-in.
- `npm pack` determinism was checked within one npm version only.

## Sources

- OCI distribution spec 1.1, referrers API and fallback tag schema: https://github.com/opencontainers/distribution-spec/blob/main/spec.md
- OCI image spec, artifact guidance (`artifactType`, empty config): https://github.com/opencontainers/image-spec/blob/main/manifest.md
- CNCF Distribution: https://github.com/distribution/distribution
- oras CLI: https://github.com/oras-project/oras
- Verdaccio: https://github.com/verdaccio/verdaccio
- npm registry API (packument, `dist.integrity`): https://github.com/npm/registry/blob/main/docs/REGISTRY-API.md
- npm unpublish policy (npmjs.org forbids reusing a version) is secondary, from npm's docs: https://docs.npmjs.com/policies/unpublish
