# Standards coverage in code review

*Status: implemented and exercised locally, 2026-12-01. This is about the box. The maintainer SDLC uses a read-only CLI to find missing evidence and review file types. Operators can supply their own coverage policy.*

**Use the existing score report as evidence and Git plus a reviewed policy as the denominator.** When a collector silently drops a file, deriving both from the collector would make the missing file disappear twice. An independent assignment keeps it visible. The local command reads one coverage policy. File types and scope come from the checkout and policy. The operator selects the checks to adopt. [Decision](../decisions/D01M9KCN6THBGZ755SK39TT3XXT.md) [Research](../audits/test-coverage-market.md) · [Decision](../decisions/D01M8S22B2H4HNQX22FK7KG62T4.md)

## Read a real change

```sh
seikika tools coverage .
seikika report .seikika --skip runner,github-actions -o json --out /tmp/scores.json
seikika tools coverage --report /tmp/scores.json --path package.json
seikika tools coverage --report /tmp/scores.json --path .seikika/standards/cli.yaml
seikika tools coverage --report /tmp/scores.json --changed-since HEAD --format json
```

On this checkout, the package command shows the existing manifest scorecard and its observed rule outcomes. Selecting the CLI standards fragment shows each declaration and its rule outcomes. For example, the declaration of `operator-cli/args-described` has observed failures for `tested` and `pins-both-outcomes`. The owner can use its pointer and subject ID to add passing and failing fixtures. For a PR, pass the Git merge-base with the target branch to `--changed-since`. The comparison is between the given revision and the working tree.

## Contract for a CI job or agent

| Input or output | Semantics |
| --- | --- |
| File inventory | The checkout root, existing regular files in the Git index and unignored working-tree additions. Deleted paths, symlink entries and submodules have no rows. The patch view restricts to changed paths and untracked additions. Empty and deep directories contribute no synthetic rows. |
| Expected subjects | `.seikika/coverage.json` or `--policy FILE`. Each assignment has a scorecard, root-relative file globs, optional exclusions and either a literal subject prefix or a definition kind. `**/` also matches at the root. Exclusions are scoped to their assignment. The maintained profile deliberately covers six scorecards. A file without an assignment is an invitation to review scope. |
| Meta subjects | The same extractor as `skills preflight` reads named declarations in selected source fragments. The policy supplies the portal namespace. Each declaration carries a stable subject ID and an RFC 6901 pointer into its owning document. An edit that moves a rule changes its pointer. Duplicate identities across files are errors. |
| Observed subjects | A full `seikika report -o json` generated with this version supplies the portal, snapshot, Git revision, connector skips, fixture flag and rule maps. A compact ratchet baseline can omit clean rows, so the importer rejects it. Fixture-mode, wrong-portal and wrong-revision reports also produce input errors. |
| Policy reach | Count distinct files with an enrolled subject over every file in the selection. Teams can expand or explicitly constrain the six-card profile after reviewing these paths. |
| Evaluation coverage | Count distinct enrolled (scorecard, subject) pairs. A pair is fully evaluated if its row is active and contains at least one rule and every reported rule has a known outcome. A fail counts as evaluated. A waived rule preserves the portal's observed exception. `withFailures` counts subjects with any unwaived failure, including a subject with another rule unknown. Divide summed counts, with an empty denominator shown as no applicable evaluations. |
| Missing evidence | `unmeasured` means discovery without an input report. `missing` means an expected identity has no row in the supplied report. `skipped` preserves an explicitly skipped row. `unknown` means a row lacks a complete rule map or has an unknown rule. Every state retains the stable subject ID. |
| File types | The `fileTypes` map groups all selected paths by case-sensitive final suffix, or basename for extensionless paths and dotfiles. It distinguishes `go.mod`, `package.json` and Dockerfile naming conventions. Each group lists the count, count in review scope, a sample path, and the policy review if present. Types are a path-based proxy for languages. Shebangs, embedded syntax and generated code can need manual review. |
| New type gate | In patch mode, `introduced` means at least one selected path has a type that was absent from regular files in the review scope at the supplied base. Optional policy globs in `fileTypeReviewExclude` apply to both trees. Without a base the field is null. `--fail-on-new-type` exits 1 if an introduced type lacks a nonblank entry in `fileTypeReviews`. The PR workflow uses this gate independently of enrollment and test outcomes. Review existing file types via the full inventory. |
| Report exchange | `seikika-standards-coverage/v2` on stdout. It includes the selected revision/base/path, policy and report digests, counts, per-file observations and exclusions. The stderr channel carries input errors. |
| Review and CI | The default Markdown can be attached to a PR. Single-file mode expands non-passing rules. JSON can be stored as a CI artifact or queried with jq. A valid report exits 0. `--fail-on-gap` exits 1 for missing, skipped or unknown enrolled subjects. A file with no assignment contributes zero obligations. Invalid inputs exit 2. The existing Seikika ratchet handles regressions in the rules themselves. |

For a second portal, take the scorecard name and subject ID prefix from a known score and author the expected scope independently. For example, this policy enrolls every npm manifest in a portal named `demo` and each locally declared rule in its standards fragments. Save it in the checkout or pass its path with `--policy`.

```json
{
  "format": "seikika-coverage-policy/v1",
  "portal": "demo",
  "assignments": [
    {"scorecard": "npm-hygiene", "files": ["**/package.json"], "prefix": "pkg:"},
    {"scorecard": "meta-rule", "files": [".seikika/standards/*.yaml"], "definition": "rule"}
  ]
}
```

An agent can list the concrete definitions that need better rule tests with this query against a generated report.

```sh
seikika tools coverage --report /tmp/scores.json --format json > /tmp/coverage.json
jq -r '.files[] | .path as $p | .observations[]
  | select(.scorecard == "meta-rule" and .rules.tested == "fail")
  | [$p, .pointer, .subject] | @tsv' /tmp/coverage.json
```

**Operating limits.** A Git revision identifies a commit. A supplied score snapshot can predate edits to an already-dirty working tree at that commit. Generate evidence after the change in the same CI job, then archive the inputs and output together. Write artifacts outside the checkout or to an ignored directory. The join trusts the rule list produced by the scorecard engine. Operators review changes to eligibility globs and the independent inventory. Removing a rule or excluding a path can lower the denominator. File rows currently describe local scope and standalone files. Dynamic CI matrices, externally managed checks and embedded CSS need explicit evidence and enrollment. The CLI emits a patch snapshot, with no persistent trend database or automatic forge publication.

## Adoption decision

Start new checks in report-only mode. Name the defect a rule should catch, test one clean and one broken case, and let the owner decide whether to enroll it. For Seikika, retain the existing 14-manifest policy. PR #288 adopted the dedicated npm checks alongside the manifest policy. The UI CI job runs three Stylelint correctness rules on standalone CSS via `pnpm check`. The earlier trial found 12 duplicate selectors that need cascade review before that fourth rule can become a gate. Expanding scope to component styles needs syntax-specific fixtures. [Local pilot and commands](../../experiments/standards-coverage/README.md)

A general-purpose linter runner, a new hosted review service and a second meta-scoring engine would duplicate existing tools. If another adopter needs external observations, first consume its native report through an existing Seikika connector. Add an adapter only when it can return the complete set of subjects it checked, including clean files. A future forge view can consume this versioned JSON and join changed definitions to lines at the reviewed revision.

## Sources

[Coverage market and alternatives](../audits/test-coverage-market.md) · [Seed coverage policy](../../.seikika/coverage.json) · [JSON Schema](../reference/standards-coverage.schema.json) · [Existing npm policy](./package-standards.md) · [Pilot](../../experiments/standards-coverage/README.md)

## Report team implementations

Use `seikika tools coverage runs` for revision-bound evidence of the team's required capabilities. A policy defines team, capability and files independently of its providers. Completed checks from overlapping engines contribute each file once. The package publishes these facts through the existing runner, entity, scorecard and report interfaces. The six-team rehearsal verifies replacement, partial runs and absent evidence. [Producer contract](../../packages/capability-coverage) · [Rehearsal](../../experiments/capability-coverage)
