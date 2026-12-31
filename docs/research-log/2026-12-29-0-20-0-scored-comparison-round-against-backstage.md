---
date: 2026-12-29
---

# 0.20.0 scored comparison round against Backstage

## Conclusion

The first scored round of the Seikika-vs-Backstage comparison against a **published release
containing PR 833** — `v0.20.0` (commit `106076cf9`, image `seikika-local:0.20.0`, OpenFGA
v1.22.1) versus Backstage v1.58.0 (`@backstage/create-app` 0.9.5, Node 24.24.0). Scored by the
pre-registered `vs-backstage-*` comparative scorecards and the parity rule
(D01M857ZB468ZM2YS6GNSEG6YB9, medians within 10%).

**Seikika is ahead or at parity on eight of the nine factors, and behind only on capabilities —
and there solely on `community` (4 contributors vs 2,826).** Every functional capability now
ships and scores at parity: docs, API docs, docs search, templates, Kubernetes, notifications,
scorecards, permission rule and MCP read. This is the change from round 3 (2026-11-23), which was
behind on capabilities because 0.19-era Seikika lacked docs, templates, Kubernetes and
notifications.

Reported-not-yet-pushed: per the coordinator, the run is kept local and saved as a patch while
GitHub's machines are reserved for the 0.21.0 release; nothing is pushed until 0.21.0 is out.

## Factor verdict (48 rules)

| Factor | Result | Notes |
|---|---|---|
| Performance | **ahead** on all 7 | ready 1.06 s vs 5.2; catalog-readable 3.0 s vs 53.8; get 35,685 vs 2,211 rps; list 2,489 vs 192 rps; cold get 21,043 vs 2,394 rps; recovery 0.46 s vs 3.19 |
| Footprint | **ahead** on all 5 | idle 112 vs 432 MB; loaded 217 vs 795 MB; install 319 vs 668 MB; 2 vs 44 adopter files; 306 vs 1,361 lines |
| Security defaults | **ahead** on 3, parity on 5 | owner-only fields + both extension-isolation rules ahead (credential isolation measured true on the image); loopback fails for both |
| Supply chain | **ahead** on all 4 | 1,349 vs 2,848 packages; 17 vs 87 known vulns; **1 vs 60 high vulns**; provenance 100% vs 0% |
| Change safety | **ahead** on all 4 | upgrade 0 vs 48.2 lines; **rollback 1 vs 1.2 steps**; offline-validate and change-preview Seikika-only |
| Org fit | **ahead** on repo-scoped, parity on federation | both `federates` false (see note) |
| Agent surface | **ahead** on 2, parity on mcp-by-default | tools/list 14.8 vs 23.8 KB; get-entity 253 vs 608 B; 27 tools (24 read-only) vs 13 (9) |
| Extensibility | **ahead** on both | any-language, without-rebuild |
| Capabilities | **BEHIND** | 12 of 13 rules at parity; behind only on `community` (4 vs 2,826 contributors) |

## Losses, stated plainly

- **Capabilities is behind**, entirely because of `community`: 4 contributors to seikika/seikika
  (three are agents) against 2,826 to backstage/backstage. This is ecosystem maturity, not a
  product capability; every capability rule is at parity.
- **`highVulns` = 1** for Seikika, from OpenFGA 1.22.1 (GHSA-637h-v79h-mvqf / GO-2026-7047,
  severity 7.1). It fails the absolute `high = 0` bar, though it is far under Backstage's 60.
  Seikika pins and bundles OpenFGA, so a newer OpenFGA would clear it. Filed to the
  production-grade thread.
- **`rollbackManualStepsPerRelease` = 1** for Seikika, failing the 0-step bar (Backstage 1.2).
  This is new in 0.20.0: going back to the previous version by binary swap needs one manual step,
  `SEIKIKA_REPLACES_POLICY=<active hash>`, because the policy guard treats the older version's
  policy as a replaced one. Rolling back by restoring a pre-upgrade backup still needs no step.
  Filed to the production-grade thread.
- **loopback-by-default** fails for both products (each binds every interface as shipped).

## Facts re-verified against the released 0.20.0 (not carried forward)

- Security probes (`surface.py` on the release binary): anonymous read, forged identity and
  anonymous MCP all refused (401); the read client cannot delete (405). All true.
- MCP surface (`surface.py`): 27 tools, 24 read-only; tools/list 14,823 B (≤ 32 KB); get-entity
  253 B (≤ 4 KB). The tool set firsthand-confirms the subsystems behind the capability facts:
  `workloads`/`workload_activity`/`workload_logs` (Kubernetes), `search` (docs search),
  `panels`, and `preview_action`/`run_action`/`list_actions` (templates/actions). `capMcpRead`
  evidence updated from the effort branch to this release.
- Extension credential isolation (`sandbox.py` on the image): true; the unconfined control
  correctly leaks, so the probe is sound. Confinement is best-effort (Landlock host).
- Multi-instance serving and second-readable lag (`instances.py`): both serve the same catalog.

A fact to revisit: `federates` is recorded false with evidence "designed, not built (D68)". That
is stale for 0.20.0, which ships the federation connector and `seikika run`'s federation
request/approve/reject (actions up, runs down; D01M86BY3YQX3SA1W99QXF1QA1H). Full cross-portal
federation is still partial, so the value does not clearly flip, and Backstage is false either
way, so the factor outcome is unchanged (parity). Flagged for the maintainers to re-decide.

## Harness fixes needed to run against 0.20.0

Two fixes, neither touching measurement logic (recorded in the benchmark entry's `changed`):

- `prepare.sh` derived the image's program list with a regex over `stage-image-archives.sh`;
  0.20.0 renamed/added binaries (it maps `seikika`→`seikika-cli` for the archive stem, and the
  program set grew), so the regex grabbed `seikika-cli` and a commented name and `cp` failed. Now
  it calls `stage-image-archives.sh --list "" <tag>`, the script's own authoritative program
  list.
- `footprint.py` used `ThreadPoolExecutor` (provenance verification) without importing it.

Both are reported as maintainer-SDLC friction.

## Independent adjudication (2026-12-29)

Two fresh agents each adjudicated independently, given the records, the raw per-run JSON, facts.yaml
and the pre-registered rules but not this write-up or any runner conclusion. **Both reproduced the
verdict exactly** — 8 of 9 factors ahead-or-parity, behind only on Capabilities via `community` —
with **no record value unsupported by the raw data and nothing overturned**. Both recomputed the
5-run 10k medians and confirmed every performance figure is the exact median, and that footprint,
instances, surface, sandbox and upgrade match the records field-for-field.

They flagged one correction, which does not change any outcome: the `capNotifications` evidence
string was stale ("on the effort branch, not yet on a release") and has been corrected to cite the
released v0.20.0. They also noted (not overturns) that `federates: false` is conservative/possibly
stale, that Supply chain and the `rollback-steps` rule are relative wins while Seikika still fails
those absolute bars, and that the `rollback-steps` parity margin is thin. Reports:
`/mnt/project-files/backstage-effort/scored-0.20.0/adjudication.md`.

## Method and provenance

- `WORK=/tmp/bc SEIKIKA_RELEASE=v0.20.0 ./prepare.sh` (archives checksum-verified; image built
  locally from the tag's Dockerfile because the registry is unreachable in the session) →
  `./run.sh` → `snapshot.py`. REPS=5, SIZES=1000 10000, one arm at a time on a 4-vCPU VM.
- Both corpora from `gen.py` (fixed seed); `ownersDigest` matched across arms at each size, so
  both arms answered the same reads.
- Supply-chain scan used osv-scanner 2.2.4 with its cached offline advisory DBs (Go, crates.io,
  npm); both arms read one DB state. Provenance used the `gh attestation` GitHub-API path because
  the Sigstore TUF roots are blocked in the session.
- Records: `.seikika/comparisons/{seikika,backstage}.yaml`. Benchmark outcome updated in
  `.seikika/benchmarks/backstage-compare.yaml` with `experiments/claims/backstage-compare/decision.json`
  (scope: outcome); `check:claims` passes. Raw JSON in
  `/mnt/project-files/backstage-effort/scored-0.20.0/`.

## Threats to validity

The adopter files and lines are not like for like: Seikika's come from `examples/repo-portal-starter`,
which scores one repository, and Backstage's from a whole create-app portal. The upgrade measure starts
from a Seikika starter too. The next scored round should use a portal that serves a catalog, such as
the output of `seikika init --from-catalog`.

As in the harness README: one VM and one replica each (no scaling claim); Backstage's allow-all
policy makes no authorization calls on a read while Seikika checks each decision once per snapshot;
the image is built locally on `buildpack-deps:bookworm-scm`; the advisory DB is a few days old but
equal for both arms; this round has no independent adjudicator yet (round 3 did) — the patch is for
review before it becomes the pushed scored baseline.
