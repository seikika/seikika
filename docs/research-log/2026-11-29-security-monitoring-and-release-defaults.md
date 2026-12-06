---
date: 2026-11-29
pr: 218
commit: caf8340c73
---

# Security monitoring and release defaults

On 2026-11-29, ran the new security workflow commands against `main` at
`d6249d36` with the monitoring change applied. OSV-Scanner checked `Cargo.lock`
and seven npm or pnpm lockfiles. It reported zero unsuppressed findings after
applying the two documented RustSec suppressions. Authenticated zizmor reported
zero known-vulnerable action references.

Checksum-verified the Linux x86_64 v0.2.1 CLI and git-files connector and ran the
reference portal on an ephemeral port. The shipped CLI refused off-loopback
`dev` authentication without acknowledgement. In `PORT` mode, unauthenticated
REST and MCP calls returned HTTP 401. This host lacks Landlock. The release
reported two refused connectors in `required` mode and reported the unconfined
git-files connector in `best-effort` mode. The Landlock enforcement test still
requires a supporting runner. [Security contracts and monitoring](../design/security-operations.md)
