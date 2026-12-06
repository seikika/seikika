---
date: 2026-11-24
pr: 91
commit: 08f071aab8
---

# OpenFGA v1.23.0 vs SpiceDB v1.57.1

**Context:** `experiments/openfga-spicedb-compare`

Five alternating timed rounds per product on one VM (memory datastore, gRPC, 16 workers, a 33,200-relationship corpus; 1,774 s in all, each run gated on load average below 1.0). Both servers gave the same decisions and lists in every round, and both matched an independent Python evaluation of the model. Medians: check p95 20.07 ms vs 2.05 ms, 1,473 vs 15,662 checks/s, list p95 3.24 vs 9.07 ms, loaded RSS 101.5 vs 306.4 MB. govulncheck found 0 called vulnerabilities in OpenFGA and 7 in SpiceDB; `slsa-verifier` passes on OpenFGA's `openfga.intoto.jsonl` while `gh attestation verify` returns 404 for both. Pre-registered tally: OpenFGA ahead on footprint, supply chain, modelling and ecosystem, at parity on operability, behind on performance. The report's rule (behind on a factor if behind on any rule) gives ahead on 2 factors, behind on 4; all 30 per-rule standings match the harness's. The records loaded with no `compare.missing`; `seikika validate` does not run that check, `seikika report` does. The portal had said "23k relationships"; the corpus is 33,200 and the text now says 33k.
