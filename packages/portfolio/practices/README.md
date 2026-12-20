# Repository evidence

An operator can score a repository before its maintainers adopt Seikika. The package registers
a local data reader as `census` and three repository scorecards. Scoring reads
local JSON. No upstream code runs. Review the contents before publishing. Keep credentials,
private data and unreviewed source files outside the portal.

## Install and replay

The four packages live at `packages/portfolio/{practices,go,language,scope}` in seikika/seikika.
Use a full, reviewed Git commit containing these packages. The CLI release number and package
version are independent. Install `seikika`, `seikika-connector-runner` and `seikika-data-facts`
from the same build (0.17 or later, or the source revision you chose). Add them to PATH.
From a new directory containing a generated leaf's `repository.json` and `language.json`, run

```sh
: "${REV:?Set REV to the reviewed 40-character commit}"
spec=github:seikika/seikika/packages/portfolio/practices@$REV
cat > seikika.yaml <<EOF
apiVersion: seikika.com/v1alpha1
portal: {name: review, title: External observations, owner: 'group:maintainers', seikika: '0.12'}
include:
  - {package: $spec, with: {}}
EOF
seikika install .
seikika install --frozen .
seikika validate .
seikika report . --skip seikika,seikika-assessments,seikika-languages -o web --out ../review
seikika vendor "$spec" --portal .
```

Commit the manifest and lock together. Vendoring copies the package to `packages/public-practice`.
For offline scoring change the include to that local directory. The optional GitHub collectors ship
inside it. With Python 3.12, PyYAML 6.0.3 and gh available, run
`python3 -m collectors.refresh --help` from the vendored directory. Collection is a separate
operator action with GitHub read access. Have contributors review the roster before collection.

## Producer contract for 0.2.0

Any producer can supply a JSON array with one repository in `repository.json` and an array of
language observations in `language.json` (empty for this package alone). The parent owns the
roster. A full leaf also includes go-practices and language-practices. See `project.yaml` for the
field mapping and the adjacent OpenClauseSpec files for the exact evidence requirements.

- Set a stable `id`, forge path in `title`, project name, stage, observation date, revision,
  immutable URLs in `proof` and `sourceUrl`, and scope in `coverage`.
- Use `pass`, `fail` or `unknown` for the six evidence fields. A public response with no known
  context count cannot justify a failed check. Member-only observations leave security and Go
  results unknown. Unknown inputs cause the corresponding rule to be skipped.
- Use empty arrays for `signals` and `citations` and `unmeasured` for `fileDigest` when no
  repository-specific inspection was made. Additional checks are explicit operator policy.

The workspace connector trusts the producer's measurements. A digest binds the publication bytes.
It does not authenticate a maintainer or establish execution, enforcement or effectiveness. Keep
incompatible changes to this contract on a separate version.
