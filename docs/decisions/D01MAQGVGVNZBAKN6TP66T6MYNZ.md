---
id: D01MAQGVGVNZBAKN6TP66T6MYNZ
decided: 2026-12-25T21:40:00Z
---

# `seikika install` fetches the programs a portal lacks, OpenFGA included

## Decision Outcome

**One downloaded CLI is enough to serve a portal. `seikika install` fetches the first-party connectors from the CLI's own
release and the OpenFGA server from its release, unless the machine has them.** This is about the box, the operator SDLC
and the top-down end.

1. **Three rounds of [setup-ab](../../experiments/setup-ab-3/RESULTS.md) lost on tool calls.** In the round 3 logs the
   operator unpacked the connector archives by hand, put them in one directory with OpenFGA and set two variables. A
   person who follows the guide does the same work.
2. **`install` already did this for `github:` connectors.** A `builtin:` program that the machine lacks now takes the same path:
   the archive of this CLI's version, checked against `seikika.lock`, or against the release's published SHA-256 the
   first time.
3. **OpenFGA's digests are in the CLI.** They are the ones the server image pins, and a test compares the two. The version
   changes only with a Seikika release.
4. **What the machine has wins.** `SEIKIKA_CONNECTORS_DIR`, `SEIKIKA_OPENFGA_BIN`, the CLI's directory and `PATH` come before the
   cache, so mise, the container image and source checkouts behave as before. A checkout that can build the program is not
   given a released one, which would hide a missing build.
5. **Not reachable is a warning, a wrong digest is an error.** Portals run `install` offline and skip connectors on purpose.
6. **`init` may leave the portal without an administrator.** This changes point 4 of
   [D01MAPQAEXD8QH27C5F1V53771M](D01MAPQAEXD8QH27C5F1V53771M.md): `--admin` is optional, and nobody gets the role without it. Point 6
   stands. A repository that alone defines groups must still be named.
7. **Rejected: one archive with everything in it.** Seikika would redistribute OpenFGA in five more archives, and mise and
   the installers would need a second layout. `install` lets OpenFGA's own release deliver it.
8. **Rejected for now: a `service:` identity for programs.** A token whose name is nobody's already reads what every signed-in
   person reads. [user-sdlc.md](../design/user-sdlc.md) keeps the full design.

## Consequences

**Third-party terms.** OpenFGA is under the [Apache License 2.0](https://github.com/openfga/openfga/blob/v1.22.1/LICENSE), which
permits this use. The operator's machine downloads it from its publisher. Seikika already ships it in the server image.

## Confirmation

**Owner:** the maintainers of `seikika install`.

**Reopen when** a portal gets a program its operator did not expect, an organization cannot reach the release host and
`SEIKIKA_RELEASES_URL` does not help, or OpenFGA changes its license or its release layout.

**Status:** ✅

**Where:** [install.rs](../../crates/seikika-cli/src/install.rs), [artifacts.rs](../../crates/seikika-model/src/artifacts.rs),
[catalog_files.rs](../../crates/seikika-cli/src/init/catalog_files.rs), [the guide](../../npm/site/src/content/docs/operators/catalog-files.md)
