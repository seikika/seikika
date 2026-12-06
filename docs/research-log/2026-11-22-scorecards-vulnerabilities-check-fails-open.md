---
date: 2026-11-22
commit: 4a48d0ba62
---

# Scorecard's Vulnerabilities check fails open

On CI, with network access, Vulnerabilities scored below 10: OSV listed 23 advisories against `Cargo.lock`, among them RUSTSEC-2026-0543, -0555 and -0459. The ratchet failed against a baseline made here. Here `api.osv.dev` is refused by the egress proxy, and Scorecard 5.7.0 scored 10 ("0 existing vulnerabilities detected"), exited 0 and printed nothing on stderr. That is an error read as zero findings, the failure the box A/B harness guards against. The score also moves whenever an advisory is published. Seikika for Seikika now runs the other ten `--local` checks (`--checks`), and the vulnerabilities themselves are open (openssf-template.md O5)
