---
date: 2026-11-21
commit: 2cd3a561c4
---

# Standards lifecycle A/B, rerun B′ (R3)

**Context:** `experiments/standards-ab/rerun`

Arm B's prompts and harness, unchanged apart from paths and a read list that left out `experiments/` and the research log (which hold the truth), on fresh copies at the same commits, with the Seikika built after D01M7Z2ZZ97VZQNTDT4QQHM3HQD. The first phase 1 launch hit an account usage limit and was discarded. **Exact in every phase** (28/28, 191/191, 37/37, 229/229, 15/15, 18 of 18 gate cases, 5 of 5 answers). Tokens, calls and time per phase: write 226k, 51, 568 s; change 103k, 23, 239 s; reuse 92k, 11, 98 s; read 89k, 11, 102 s. **Total 510k against the scripts' 445k: the bar is missed and R3 fails** (D01M7ZD07SE4ADHZP2QKA3XG67E). Both writers included a package and wrote 25 to 30 lines of manifest; the reuse phase changed 13 lines and reused the package unchanged. New friction includes a bug this round introduced: the campaign `percent` rounded 6,331 of 6,359 to 100
