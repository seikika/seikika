---
"seikika": minor
---

`seikika report --timings` prints how long each connector and the scoring took. `seikika report --cache` reuses a connector's last result when nothing Git can see in the checkout has changed, along with the connector, its config and `PATH`. Results are stored in `SEIKIKA_REPORT_CACHE_DIR`, else `$XDG_CACHE_HOME/seikika/report`. The cache is for local loops: on this repository a repeat report drops from 24 s to 1.9 s with the same verdict. CI should not pass `--cache`.
