# Round-3 fair Backstage setup (reference artifacts)

The daily-use benchmark's Round 3 gives Backstage a competent setup before rerunning the access,
browser and change tasks. See
[the research log](../../../docs/research-log/2026-12-27-daily-use-benchmark-round-3.md) for the full
procedure and results. These are the reference artifacts (the live build lives outside the repo):

- `permissionPolicy.ts` — the owner-only `catalog.entity.read` permission-policy module, added at
  `packages/backend/src/modules/permissionPolicy.ts` and wired in `packages/backend/src/index.ts`
  (replacing `plugin-permission-backend-module-allow-all-policy`), with `permission.enabled: true`.
- `template/` — the `publish:github:pull-request` scaffolder template + skeleton used for the change
  task against the GitHub stand-in.

The OIDC sign-in build follows the frozen guide `experiments/setup-signin-ab/guides/backstage-catalog-files.md`
(branch `claude/project-thread-ztsr2z`). The catalog is generated for both products by
`../round3_gen.py`. The GitHub stand-in is `examples/create-service/practice-github.mjs`
(branch `claude/project-thread-8rwgjv`).
