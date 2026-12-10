---
date: 2026-12-10
---

# Connector SDK release candidates as installed packages

Two independent consumer tests installed the Python and JavaScript SDK candidates on Linux x86-64 in temporary projects outside the checkout. Each tester used the package README and public protocol. Both generated a working reader, ran it through the host, and confirmed that running the initializer again preserved an edited reader.

| Consumer check | Outcome |
| --- | --- |
| Python package | Clean wheel and source installs worked on CPython 3.10.22 and 3.12.14. Strict mypy accepted the documented connector and rejected a reader with the wrong callback type. Twine accepted both distributions. |
| JavaScript package | An offline install from the npm tarball worked with Node 22.0.0, 22.18.0 and 24.22.3. TypeScript 5.9.3 checked the consumer with strict NodeNext resolution. Node 22.18 ran the packaged Grafana example after it was copied to the project. |
| Released and current hosts | Both generated readers passed 17/17 conformance checks on the released 0.9.0 CLI and on the 0.10.0 checkout. A drive returned the documented `example:alpha` record. Both SDKs also passed the older 0.1.1 host’s ten checks with a reader using the existing callbacks. |
| Installed Grafana readers | The wheel built from the sdist and the npm tarball each passed 27 shared command vectors, frame boundaries, HTTP 404/503, empty inventory, CLI drive, offline report, supervised collection and scoped refresh against a loopback fixture. Retry hints appeared only after negotiation. A host without welcome received messages accepted by the frozen 0.5.0 schema. |
| Documentation | The existing pinned-source walkthrough also produced `Example alpha` through the released 0.9.0 supervisor in both languages. The npm manifest and three edited pages passed their scorecards. The final Stable and Next builds produced 3,506 and 236 pages. Chromium at 390 × 844 verified links, page width, keyboard tab switching and release-specific starter visibility on the six edited routes. |
| Release | A Changesets dry run selected a minor bump from 0.1.0 to 0.2.0 for each SDK. The npm and PyPI publish dry runs accepted the local artifacts. Registry upload and registry-side publisher authorization require a release owner. |

Testing exposed three packaging and protocol issues. The SDKs could emit a lone UTF-16 surrogate that the Rust host rejected. The first wheel placed its typing marker outside the import package. The first npm instructions tried to execute a TypeScript file under `node_modules`, where Node disables type stripping. The corrected artifacts passed the independent retests.

The Python distribution uses the MIT-licensed Hatchling build backend to install a typed package while keeping the single-file runtime usable by existing vendored readers. There are no runtime dependencies in either SDK. [Hatchling license](https://github.com/pypa/hatch/blob/master/backend/LICENSE.txt)

Reproduce the installed checks with `mise run test:connector-sdks` and the release planning tests with `mise run test:release:planning`. [Verification prerequisites](../../extensions/connectors/verification.md) · [Registry release procedure](../RELEASING.md)
