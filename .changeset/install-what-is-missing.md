---
"seikika": minor
---

One downloaded program is enough to serve a portal.

- `seikika install` also fetches the `builtin:` connectors and surfaces this machine lacks, from the release of the CLI, and pins them in `seikika.lock`. For a portal with permissions it fetches the OpenFGA server and checks it against a digest in the CLI. It uses programs that are already beside the CLI or on `PATH`. A program it cannot fetch is a warning, and a download that does not match its digest is an error.
- `openfga` is found beside the CLI and in the install cache, so `SEIKIKA_OPENFGA_BIN` is needed only for another copy.
- `--admin` is optional for `seikika init --from-catalog`. Without it the portal has no administrator. `--org-from` is still required.
- The printed steps create a token for a program, which needs no person in the catalog.
- The server's log holds colour codes only when it goes to a terminal, so the file that `serve --detach` writes is plain text.
- `seikika init` writes files that only the operator and their group can change, also under a umask that lets everyone. With `--from-catalog` it says so when no named repository defines the portal's owner.
