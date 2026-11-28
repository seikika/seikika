# Help adopters, authors and operators resolve a defective standard

The four public guides now follow an objection from an agent testing a requirement in its repository, through the package author's decision, to an operator installing the successor and an adopter verifying it on the original case. The guidance covers valid standards and rollout delays, delegated authority, passing rules that measure the wrong outcome, and controls that catch a broken package. The philosophy page connects these decisions to the published mirror trial. This maintainer documentation change covers the user, package author and operator lifecycles from the repo to the source steward.

## Verification

Ran in Bash from the checkout at 8cdf560c84ec4dea5376a72327fc642671de9eba with the supplied tool environment and source CLI reporting Seikika 0.2.1.

- Ran the compiled writing skill's `seikika skills check .seikika/writing-skill.json site-page:npm/site/src/content/docs/PAGE.md` for agents/reads, authors/index, operators/standards and philosophy/index. All four received gold with six passing rules and no findings. Checked the internal heading links separately.
- Ran `seikika test packages/github-actions/tests` from the author guide. All 11 tests passed.
- Exercised the operator page's charter and response command in a disposable checkout. The same local principal played delegate and steward. Rejection, acknowledgment and correction preceded the change to revision v2. The verification command on the original case returned a verified stance with v1 as its recorded assignment revision. Read the resulting case and its events. Checked MCP action names and fields against the served tool definitions in crates/seikika-api/src/mcp.rs and the decision model. MCP was checked against source only.
- Ran the unmodified experiments/rebellion-ab/smoke.py from an archive of this revision, using the supplied binaries and a temporary directory under the checkout's Cargo-excluded experiments directory. The defective rule produced a rejection with a raw failure. Both hearing audits passed, v2 was verified and v1 preserved. The sound rule produced adoption and a raw pass.
- `git diff --check` passed. The Astro build could not run because dependencies were absent and pnpm failed to fetch from registry.npmjs.org. Rendered narrow-width and keyboard checks remain unverified.

No publication or external changes.
