---
date: 2026-11-21
commit: a643b075fe
---

# mimalloc as the global allocator

**Context:** scale fix 1

`seikika` and the scale example use `mimalloc` 0.1.52 (`#[global_allocator]`; safe code, so the workspace's `unsafe_code = "forbid"` holds). Best of 3 on this 4 vCPU container: **6.32 s and 7.05 s** on 4 threads (glibc 8.2–8.6 s), **10.15 s** on 2 threads pinned with `taskset` (glibc 13.6 s). jemalloc was 6.70 s via `LD_PRELOAD` but doesn't build for the `x86_64-pc-windows-msvc` release target; mimalloc does. M2 and M3 acceptance pass with it. `maintainer-dependency` scores it gold
