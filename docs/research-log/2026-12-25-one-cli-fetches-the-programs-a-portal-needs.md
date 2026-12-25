---
date: 2026-12-25
---

# One CLI fetches the programs a portal needs

Checked on Linux x86-64 with a debug build of this branch, PostgreSQL 16 and a `PATH` that held only `seikika` and the
system's programs. A local server stood in for this build's release, because the version is not
released. It passed every other download on to github.com. `SEIKIKA_RELEASES_URL` pointed at it.

- `seikika init portal --from-catalog repos --org-from org --name acme` wrote the portal in one run and said that it has no
  administrator.
- `seikika install portal` cloned the Backstage package, fetched the three connectors, and fetched OpenFGA 1.22.1 from its own
  GitHub release. It wrote the package and connector digests to `portal/seikika.lock`. A second run downloaded nothing.
- `seikika serve portal --detach` found all of them without `SEIKIKA_OPENFGA_BIN` or `SEIKIKA_CONNECTORS_DIR`. `seikika doctor` listed
  them.
- `seikika token create --user catalog-reader --scope read` gave a token that read all nine entities of the example, with
  `"admin":false`. The only redacted fields were `email` on the two people and `apiSuppliers` on the component.

`crates/seikika-cli/tests/install.rs` covers a missing release, a connector archive that changed after it was pinned, and
an OpenFGA archive with the wrong digest. OpenFGA's five digests come from the release's `checksums.txt`. Only the Linux
x86-64 archive was downloaded and run.
