# Local Open Code Review

[Require a local review before committing](https://seikika.com/packages/local-code-review/).

Maintainers review the staged diff before each commit, resolve findings,
and record the review in a Git trailer. This package carries the result
into Seikika. The reviewer runs Alibaba Open Code Review (OCR) locally.
A host agent can use delegate mode with its existing model. A maintainer
with a configured OCR provider can run `ocr review` directly.

## Review and commit

Install the OCR CLI
(`npm install -g @alibaba-group/open-code-review@1.14.4` for the tested
version). Stage the files or hunks you intend to commit. Run from the
checkout root with Python 3 and a configured Git author. The helper is the
same file the package runs: point `review` at it in a clone of the revision
you pin, or at this directory in Seikika's own checkout.

```sh
review="$SEIKIKA/packages/local-code-review/review.py"
candidate=$(python3 "$review" candidate)
ocr review --commit "$candidate"
```

`candidate` prints a note on stderr when the staged files share none with
the commits the branch already adds to `origin/main`: often the next change,
staged on the previous change's branch. The note shows how to move it to a
new branch; the candidate is printed either way.

For delegate mode, give your reviewing agent the candidate ID. Have it
run `ocr delegate preview --commit "$candidate"`, resolve the selected
files with `ocr delegate rule --commit "$candidate" -- <paths…>`, and
inspect their diffs with
`git diff "$candidate^" "$candidate" -- <path>`. Review the findings and
skipped files. File selection or rule lookup alone leaves the review
incomplete.

Fix findings that need action, stage the fixes and review the new
candidate. Once you accept the findings, record your attestation and
commit.

```sh
trailer=$(python3 "$review" trailer "$candidate") &&
  git commit --trailer "$trailer" -m "Describe the change"
```

The candidate is a detached Git object. Creating it leaves your branch
and working files in place. Its id depends only on the staged tree and
the parent, so running `candidate` again on the same index prints the
same id, and `test "$(python3 "$review" candidate)" = "$candidate"`
checks that the staged change is still the one reviewed. Its first-parent diff contains the staged
hunks, including staged deletions. For an amendment, pass `--amend` to
both helper commands, use `git commit --amend`, and replace the old
review trailer in the message. For the first commit the helper uses an
empty base. For a merge commit, review the result relative to its first
parent.

## Review against your standards

OCR adds a review checklist to the prompt for each file. Without
configuration, it picks a built-in checklist by file type. Open Code
Review 1.14.9 has no shell checklist. A `.sh` file gets the generic one,
which asks about SQL injection and XSS. OCR also skips files before the
review starts: `.bats` and `.md` files (unsupported extensions), and
paths that match its default exclusions, such as `**/tests/**/*.rs` and
`**/fixtures/**`. The preview lists each skipped file with its reason.

A project file, `.opencodereview/rule.json`, replaces the checklist for
the paths it names and brings skipped files back with `include`. Compile
the checklist from the same scorecard and rubric your CI and agents use,
so the three cannot drift:

```sh
seikika skills compile RECIPE --format review-rule --out-dir .opencodereview/rules
```

The checklist lists the rules tools already enforce, so the reviewer
leaves those to the tools. Then it lists each rubric criterion with its
question, guidance and a passing and a failing example, then the guide
sections the recipe names. Point `rule.json` at the file:

```json
{
  "rules": [
    {"path": "**/*.{sh,bash,bats}", "rule": ".opencodereview/rules/edit-seikika-shell.md"}
  ],
  "include": ["**/*.bats"]
}
```

`ocr rules check PATH` shows the checklist that applies to a path.
OCR reads these rules as follows:

- Precedence: `--rule` beats the project file, which beats
  `~/.opencodereview/rule.json`, which beats the built-in rules.
- Within one file, the first `path` that matches wins.
- A matching rule replaces the built-in checklist. To keep both, set
  `merge_system_rule: true`.
- `include` and `exclude` come from the highest-priority file that sets
  either one, and are not merged with lower files. A project `include`
  therefore makes OCR ignore your global `exclude`.
- `ocr rules check` ignores `include` and `exclude`. Use
  `ocr delegate preview` to see which files OCR selects.

Seikika's own checkout does this for its shell scripts and Bats suite.
`scripts/check-generated.sh` fails when the compiled checklist is stale.

## Score a commit

Include the package from a pinned revision. Seikika runs its own review
helper from the checkout root, so there is nothing to copy; the job needs
`python3` and `git` on PATH.

```yaml
include:
  - package: github:seikika/seikika/packages/local-code-review@<revision>
```

It scores HEAD. To score another commit, set `revision` to any Git
revision the checkout can resolve. The checkout must contain that commit
and its first parent's tree.

```yaml
include:
  - package: github:seikika/seikika/packages/local-code-review@<revision>
    with: {revision: HEAD~1}
```

`seikika report .seikika --all` shows the commit ID and the outcome of
`reviewed-before-commit`. A single trailer containing both the actual
base tree and the result tree earns the reviewed level. A missing,
copied-from-another-diff or conflicting trailer fails. The trailer is a
maintainer's declaration that the review took place. Git can verify the
diff it describes. A squash or rebase that changes the diff needs a new
review to earn the same result.

Seikika maintainers can score their latest local commit with
`seikika report .seikika/commit-review --all`. This dedicated portal
keeps the evidence attached to the developer's commit when a forge
creates a separate merge commit.

## Limits and compatibility

- The trailer is a declaration. The package checks that it names the
  committed diff, not that the review was thorough or that OCR ran.
- A shallow clone without the first parent's commit cannot be scored: the
  job fails and the commit gets no record.
- The public surface is the parameters, the `ReviewedCommit` fields, the
  `reviewed-before-commit` rule and the `Open-Code-Review: v1` trailer
  format. A renamed parameter keeps working, marked `deprecated:` with its
  replacement, until the next major version. `evidenceCommand`, which named
  the helper's path, is deprecated in favour of `revision`; a value that
  runs the helper still scores the revision it names, and any other command
  still runs as your own producer. While it is set, `revision` is ignored.
- It needs a Seikika that substitutes the package directory token in
  fragments.

[Open Code Review](https://github.com/alibaba/open-code-review) ·
[Package test portal](tests/seikika.yaml)

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `revision` and review evidence for a commit.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/local-code-review/tests` and inspect the 2 fixture checks.
This check covers Git commit IDs and local review records. Verify other provider versions separately.
A review of an earlier commit cannot establish acceptance of the working tree. Verify the revision and reviewer.
