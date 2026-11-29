# Local Open Code Review

Maintainers review the staged diff before each commit, resolve findings,
and record the review in a Git trailer. This package carries the result
into Seikika. The reviewer runs Alibaba Open Code Review (OCR) locally.
A host agent can use delegate mode with its existing model. A maintainer
with a configured OCR provider can run `ocr review` directly.

## Review and commit

Install the OCR CLI
(`npm install -g @alibaba-group/open-code-review@1.14.4` for the tested
version). Stage the files or hunks you intend to commit. Run from the
checkout root with Python 3 and a configured Git author.

```sh
review=packages/local-code-review/review.py
candidate=$(python3 "$review" candidate)
ocr review --commit "$candidate"
```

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
and working files in place. Its first-parent diff contains the staged
hunks, including staged deletions. For an amendment, pass `--amend` to
both helper commands, use `git commit --amend`, and replace the old
review trailer in the message. For the first commit the helper uses an
empty base. For a merge commit, review the result relative to its first
parent.

## Score a commit

Copy the package directory into your project at
`packages/local-code-review`. Add the following to your portal manifest.

```yaml
include: [{package: ../packages/local-code-review}]
```

The runner executes
`python3 packages/local-code-review/review.py evidence` from the
checkout root and reads HEAD. Set `with.evidenceCommand` to the helper's
location if installed elsewhere. To score another commit, append its
revision to that command. Use a checkout containing the commit and its
first parent's tree.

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

[Open Code Review](https://github.com/alibaba/open-code-review) ·
[Package test portal](tests/seikika.yaml)
