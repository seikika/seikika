---
date: 2026-11-28
pr: 188
commit: 83a633f9f0
---

# First stdio connector from a released install

Ran the public author walkthrough from empty directories on Linux x86-64 with Bash, Git, curl and
the [v0.2.1 CLI binary](https://github.com/seikika/seikika/releases/tag/v0.2.1). Each run fetched
SDK source at `b7c955db7f360bb629b1d5a7b8ed1c33260a8907`. The reader needed one language runtime
and used local fixture data. The source host below was built at that same revision.

| Walkthrough variant | v0.2.1 connector test | Source host connector test | Served entity on both hosts |
| --- | --- | --- | --- |
| Python 3.10.22 | 10 passed | 11 passed | `example-item:alpha` |
| TypeScript on Node 22.18.0 | 10 passed | 11 passed | `example-item:alpha` |
| Go 1.21.13 | 10 passed | 11 passed | `example-item:alpha` |
| Raw stdio, Perl and JSON::PP | 10 passed | 11 passed | `example-item:alpha` |

For each tab, ran the setup and reader from the page, `connector drive` with the declared kind,
a deliberate unknown kind (nonzero exit), and the original drive again. Then ran `validate portal`,
`connector test --name example --portal portal`, and `serve` on loopback. The entity GET returned
the title `Example alpha` for every variant. Also built the Rust scaffold from its own directory.
With the corrected `--portal portal`, v0.2.1 reported 10 passed and its catalog drive printed
`example:alpha`. These runs used the Linux release and source SDKs. They did not qualify a registry
install, another operating system, or a customer upstream.

Built the Starlight site with `pnpm --filter seikika-site build` (83 pages). In Chromium at a
375-pixel viewport, used the keyboard to select all four language tabs and copy a code example.
Checked horizontal overflow and internal content links and fragments on the guide, protocol,
Rust, SDK, contracts, reference overview and install pages. Both new pages scored gold on
`maintainer-site`. The release check used the project's GitHub Releases metadata and binary.

Validated the six wire transcript frames against both the v0.2.1 and pinned source JSON Schemas.
TypeScript 5.9.3 also checked the consumer with strict NodeNext settings. The separate Grafana
loopback suite passed 27 shared command cases per SDK and the report, served entity, and refresh
checks on each host. At the time of the exercise the npm and PyPI connector package lookups
returned 404 and the Go module proxy listed no tagged version.
