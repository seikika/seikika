---
date: 2026-11-26
pr: 124
commit: 177b2262e7
---

# Mise maintainer setup and release install

**Context:** D01M8BJDPAP97XH4AQSQCN1C0X2

On Linux x86-64 with mise 2026.11.14, the checkout installed all 14 tools, including Rust 1.97.0, Clippy and rustfmt from an empty rustup home. Cargo build, fmt, Clippy and workspace tests passed. The frozen pnpm install, frontend checks, docs build, OpenFGA model tests and the 42-case Python parity check passed. The GitHub backend installed the separate CLI and workspace connector from the published v0.1.1 Toolbox release. For v0.2.0, `dist plan` listed the expected archives for all five targets and `dist build` produced the Linux x86-64 archives. The starter's unchanged mise config installed those archives with their checksums via a loopback GitHub API fixture. `seikika --version` returned 0.2.0, `seikika doctor .seikika` found the workspace connector, and the starter report wrote and rechecked its baseline. Live v0.2.0 downloads depend on release publication.
