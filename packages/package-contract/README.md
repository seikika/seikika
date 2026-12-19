# Package contract standard

[Check a package against its contract](https://seikika.com/packages/package-contract/).

This package is a tool in the box ([seikika-and-tools.md](../../docs/design/seikika-and-tools.md)).
`inspect-packages.py` reads each Seikika package a repository authors and prints one NDJSON
record per package for the `builtin:runner` connector. Taken out of the box, it is the same
command with the same output. It reads files only and runs nothing.

It measures [What a good Seikika package looks like](../../docs/design/package-contract-charter.md)
(D01M95S4SCV0HFGRSW0WHZT89F4): a consumer writes only what they want measured, and the package
can change everything else without asking them.

| Scorecard | Level | Rules |
| --- | --- | --- |
| Packages with a stable contract | Bronze | parameters typed and described, examples that match them, no dead parameters, a SemVer version |
| | Silver | consumers never name a file the package ships, a test portal that includes it as `package: ..` |
| | Gold | each program its jobs run named in the README, deprecations that name a replacement |
| Package contracts reviewed (advisory) | Bronze, silver | a current `package-contract-review` with no gaps |

## Use it

It needs Python 3 with PyYAML. Seikika runs the adapter from the package's own directory, so
there is nothing to copy. Include it from the checkout root:

```yaml
include:
  - package: github:seikika/seikika/packages/package-contract@<revision>
    with:
      packages: [packages/*]
      guides: docs/packages
```

Every parameter is optional: with no `with:` block it scores `packages/*` and reads READMEs only.
Set `guides` to the directory that holds `<package>.md` guide pages to check their examples too,
and `name` and `kind` to include it twice. Editing, moving or removing a configured
guide changes the review hash. Reassess against the new instructions before relying on the review.

To see the records, run the adapter alone from your checkout, with `SEIKIKA` set to a clone of
the Seikika source at the pinned revision. A package it can't read is named on stderr and gets no
record, so it never reads as a pass:

```sh
python3 "$SEIKIKA/packages/package-contract/inspect-packages.py" . --packages 'packages/*' --guides docs/packages
```

## What it can't see

- An example is a fenced `yaml` block with an `include:` key in the README or a guide page. Setup
  given only in prose is checked for copy steps (`Copy FILE …`), not for parameters.
- The inspector looks for parameter references in fragment text. A reference in a comment
  can hide an unused parameter. Whether its name says what the consumer
  wants, rather than how the package works, is the `names-intent` criterion of the review.
- A program counts as needed only when a fragment fixes it. When the consumer supplies the whole
  command, the consumer owns the program.
- Files under `examples/` are templates consumers adapt into producers they own, so naming them is
  not a leak.
- The copy check is a heuristic over sentences: it sees "copy", "copied" or "copying" before a
  shipped file's name, unless the sentence says not to. A fragment that runs a shipped file by any
  path other than the package directory token is a leak too.

## Compatibility

The public surface is the parameters above, the scorecard and rule names, the `PackageContract`
fields and the record shape. A renamed parameter keeps working, marked `deprecated:` with its
replacement, until the next major version. It needs a Seikika that substitutes the package
directory token in fragments ([packages.md](../../docs/design/packages.md) §3).
We tested Seikika 0.14.0 with Python 3.12.14 and PyYAML 6.0.4. Changes that
remove a public field or rule require a major version.

## Test it

```sh
python3 packages/package-contract/tests/test_inspect_packages.py
seikika test packages/package-contract/tests
```

`tests/fixtures/package-contract.ndjson` is the adapter's output for `tests/repository`. After
changing `tests/repository`, regenerate it and review the diff:

```sh
python3 packages/package-contract/inspect-packages.py packages/package-contract/tests/repository \
  --packages 'pkg-fixture/*' --guides guides > packages/package-contract/tests/fixtures/package-contract.ndjson
```

Then set the `subjectHash` of the fresh reviews in `tests/fixtures/seikika-assessments.ndjson`
to the new hashes.
