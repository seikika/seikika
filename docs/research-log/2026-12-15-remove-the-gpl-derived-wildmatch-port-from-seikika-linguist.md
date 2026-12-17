---
date: 2026-12-15
---

# Remove the GPL-derived wildmatch port from seikika-linguist


- **Found:** reviewing drshade/linguist#44, upstream's maintainer asked whether the `.gitattributes`
  matcher was written independently or translated from git. It was translated: `dowild` was
  "a port of `dowild` from git's `wildmatch.c`", the parser followed `attr.c`, and the unit tests
  were "every case-sensitive case in git's t/t3070-wildmatch.sh". git ships `wildmatch.c` without a
  licence notice of its own, under its GPLv2 `COPYING`. The code could not be offered under MIT.
- **Affected releases:** a crates.io graph of every published `seikika*` version (normal and build
  dependencies) found `seikika-linguist` 0.1.0 and 0.1.1, and `seikika-languages` and
  `seikika-cli` 0.10.0, 0.11.0, 0.12.0 and 0.12.1. The binaries, installers and GHCR images of
  v0.10.0 to v0.12.1 contain it too. Seikika's own sources have no git-derived code; npm and PyPI
  packages carry no Rust.
- **Replacement:** `GitAttributes` now evaluates attributes with `gix-attributes` 0.37 (gitoxide).
  Its 12 integration tests, which are this project's own scenarios and share no strings with git's
  `t0003-attributes.sh`, pass unchanged. A new differential test compares it with `git check-attr`
  (git 2.43) on 32 paths across a root and two nested attributes files; it fails on the old port,
  which ignored macros. 0.37 is the newest release that builds on the fork's MSRV of 1.89.
- **Released:** fork `main` 21d2ce3 merged upstream `756805b` and the updated topics, and
  Auto-release published `seikika-linguist` 0.2.0 through trusted publishing (Release run
  49588634224). The fork's `UPSTREAM.md` now forbids translating code or copying tests from GPL
  projects.
- **Third-party review** (D01M9DTZ6P8F44KYTRDCZH15QMB), crates new to `Cargo.lock`:

  | Crate | Licence |
  |---|---|
  | `gix-attributes` 0.37.1, `gix-glob` 0.29.1, `gix-error`, `gix-fs`, `gix-parallel`, `gix-path`, `gix-quote`, `gix-trace`, `gix-utils`, `gix-validate` | MIT OR Apache-2.0 |
  | `seikika-linguist` 0.2.0, `fancy-regex` 0.21.0, `winreg` 0.56.0 | MIT |
  | `unicode-bom` 2.0.3 | Apache-2.0 |

  Conclusion: permitted for compiling into Seikika's MIT binaries. Apache-2.0-only crates are
  already in the lockfile (15 others, among them `prost` and `opentelemetry`), so `unicode-bom` adds no
  new kind of obligation. `gix-glob`'s matcher is also modelled on git's; its provenance is
  gitoxide's to vouch for, under the licence it states.
- **Not done here (owner actions):** yank the ten crate versions above on the crates.io website
  (the publishing token has no yank scope), after a Seikika release with `seikika-linguist` 0.2.0
  is live; decide what to do with the v0.10.0 to v0.12.1 GitHub release assets and GHCR images;
  delete the fork's `topic/gitattributes` branch, which still holds the port. The fork's history
  keeps the old commits: rewriting a published `main` is against its policy.
