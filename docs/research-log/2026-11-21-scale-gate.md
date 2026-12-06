---
date: 2026-11-21
commit: d602b4b340
---

# Scale gate

**Context:** `scripts/scale-gate.py`

Callgrind 3.22 with `--separate-threads=yes`, rayon on 2 threads, 10k services, one recompute: about 75–80 s per run. **Serial path** (inclusive cost of `FullRecompute::recompute` on the main thread) 751.8M and 752.7M instructions; **parallel** (rayon's workers) 10,858.5M and 10,861.4M: repeat runs within 0.11%. Cachegrind's whole-process total repeated within 0.0025% (13,093.3M to 13,093.7M), but it barely sees the regression just fixed: the pre-fix build (`a643b07`) totals 13,289.0M (+1.5%), while its serial path is 1,219.0M (**+62%**) and its parallel work 10,734.5M (−1.1%, because the merge moved into it). The gate flags that build and passes the current one. Wall-clock time moves to a weekly workflow (`scale-slo.yml`). It runs on `vars.SCALE_RUNNER` or `ubuntu-latest`, and judges the 10 s budget only with 4 vCPU or more. **On GitHub's `ubuntu-latest`** (run for `d602b4b`): serial 751,770,292 (−0.01% from this container's baseline), parallel 10,778,382,352 (−0.74%), so a baseline recorded locally holds in CI. The first fully green CI run after these changes was `646ed66`: `rust`, `acceptance` (M2–M4, with M3 steps 9 and 10), `scale-gate` and the rest
