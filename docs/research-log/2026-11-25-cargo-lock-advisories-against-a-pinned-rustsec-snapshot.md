---
date: 2026-11-25
pr: 105
commit: 0c2572247b
---

# Cargo.lock advisories against a pinned RustSec snapshot

**Context:** D01M885GT32STM506V32XKPP37G

osv-scanner 2.7.1 (release binary, SHA-256 `fb7dab19a8bd9bbe5c3189f09d4b7ee1820c9553a23bac202648a56efd2f6ee8`) with `--offline`, reading `rustsec/advisory-db`'s `osv` branch at `944cab374a9b34d9607c8b64b5185a1e481125cb` zipped as `osv-scalibr/crates.io/all.zip` under `OSV_SCANNER_LOCAL_DB_CACHE_DIRECTORY`. It found RUSTSEC-2026-0543 (chrono) and RUSTSEC-2026-0555 (chrono-tz) in `Cargo.lock`, the same two that osv.dev's live crates.io export found. Both come only through cel 0.16's default `chrono` feature. With `osv-scanner.toml` ignoring both, the SARIF has no results. cargo-audit 0.23.0, against advisory-db `main` at `10db6998`, found no vulnerabilities and the same two `unmaintained` warnings. The scanner reads the offline database from `osv-scalibr/<ecosystem>/all.zip`, not `osv-scanner/`
