---
date: 2026-11-21
commit: ab84e8918b
---

# Serial glue removed

**Context:** scale fix 2, `seikika-derive`

Relation edges are grouped by source and carry relation names borrowed from the manifest, so an edge allocates only its target (was three `String`s plus one per lookup); inbound lists live in a `Vec` indexed by entity number; the merge runs in parallel and moves values out of fragments instead of cloning them; inbound numbers turn back into ids in parallel. Outputs are byte-identical: `seikika derive` on the reference portal, the starter and the package tests portal, and `seikika report portal --fixtures -o json`, before and after; `cargo test` passes; the ratchet matches. Stage laps at 4 threads: map 1.65 → 1.04–1.07 s, merge 0.43–0.45 → 0.14–0.16 s, relations 1.24 → 0.41–0.45 s, computed 1.20 → 0.68–0.74 s. **Best of 3: 4.79–4.90 s on 4 threads, 7.99 s on 2** (with mimalloc; 8.2–8.6 s and 13.6 s at the start)
