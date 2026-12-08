---
date: 2026-12-07
---

# Standards packages through private npm and OCI registries


**What was checked.** Whether a standards package (`packages/meta-scoring` 0.7.0) can be distributed
through a private npm registry and a private OCI registry next to git, and whether the pin that
`seikika install` writes for git packages verifies a copy from either. This was run locally in a
cloud session at `f5e7f29`, with `target/debug/seikika` 0.7.0. The registries were Verdaccio 6.11.4
and CNCF Distribution 3.0.0 (twice: a private one and an open mirror), with oras 1.3.0, npm 10.9.9 on
Node 22.23.5, git 2.43.0 and Python 3.13.18. The session had no Docker daemon, so the registries ran
as native binaries built with `go install`. Everything ran on 127.0.0.1 with htpasswd auth and no
uplink.

**Command.** `PATH="$TOOLS/bin:$PATH" python3 experiments/package-registries/run.py --verdaccio-dir
"$TOOLS/verdaccio"`. It took about 15 s. Results:
[experiments/package-registries](../../experiments/package-registries/README.md) and its `results.json`.

**Result: 28 of 28 checks passed.**
- Every copy fetched from git, npm, OCI and the OCI mirror passed the package's own `seikika test`
  (9 passed) and validated in a consumer portal.
- `seikika install` pinned `b18fa1bf…`, a hash over the package's files. The OCI copy has the same
  hash, and so does the npm copy once its generated `package.json` is dropped.
- A stdlib-only resolver, run with no node, npm or oras on `PATH`, fetched from both registries. It
  resolved `^0.7.0` and `*`, checked npm's `sha512` integrity and the OCI digests, and reproduced
  that hash. This refutes the reason D89 gave against npm (R3, "Node for every consumer").
- D89's mirror works against today's lock. The git spec's bytes came from `oras cp -r` into an open
  registry and verified with `--frozen` against the existing `seikika.lock`. Swapped content under
  the same tag was refused.
- `npm install` ran a package's `postinstall`. Verdaccio allowed `npm unpublish` and the reuse of a
  version, and OCI tags moved. The lock pin caught each of them.
- `oras push` of a directory is not reproducible: two digests after an mtime change. The
  experiment's deterministic tar.gz is reproducible.
- Distribution 3.0 has no referrers API (404). `oras attach` fell back to the referrers tag, and
  `oras cp -r` copied it.
- Verdaccio ignores `keywords:` in search.

**Not verified:**
- hosted registries (GHCR, Harbor, Artifactory, ECR, npmjs.org);
- the Bearer token flow;
- credential helpers;
- signing and verifying signatures;
- update bots;
- whether `npm pack` gives the same bytes across npm versions.

Claims about npmjs.org's unpublish policy and npm provenance are secondary.

**Supports:** [design/packages.md](../design/packages.md) §4.5 and the open question Q24.
