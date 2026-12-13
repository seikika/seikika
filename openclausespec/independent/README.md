# Independent OpenClauseSpec verifier

This implementation targets `0.3.0-draft.1`. I used the supplied `FORMAT.md` as the sole source for the format and wrote the tests independently. It uses Node.js 24 or later and `yaml` 2.9.1 (ISC). Tested on Node.js 24.22.3.

Run these commands from this directory. Skip installation if the pinned dependency is already available.

```sh
npm ci --ignore-scripts --no-audit --no-fund
npm test
node cli.mjs cli-smoke.json
node cli.mjs /path/to/conformance.json
```

The CLI accepts the case array described in `FORMAT.md`. It writes one JSON array of computed statuses in input order to standard output. Cases may omit `expected`. The verifier reads only `clause`, `facts`, `subject_matches` and `evidence`. An optional second argument selects the profile. An unsupported profile or malformed case file produces a diagnostic on standard error and exit code 2.

The module exports `verify(caseObject, version)` and `edition(clause)`. Clause and fact inputs can also be UTF-8 byte arrays. The caller is responsible for selecting a single trusted observation and checking any edition pin. The CLI assumes the specified case envelope and does not validate fixture metadata.
