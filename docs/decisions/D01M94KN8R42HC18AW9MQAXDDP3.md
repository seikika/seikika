---
id: D01M94KN8R42HC18AW9MQAXDDP3
decided: 2026-12-06T02:41:49Z
---

# `seikika report --cache` reuses connector results on an unchanged checkout

## Decision Outcome

**`seikika report --cache` reuses each in-image connector's last result when the checkout and the
connector are unchanged, and `--timings` prints how long each connector and the scoring took.
Both are opt-in and local. CI's gate never reads the cache.** On this repository's own portal, a
report takes 24 s, and 22 s of that is one connector (`workspace`, which runs `cargo` and the lint
tools). A maintainer or agent who runs the gate and then the Markdown or HTML view of the same
checkout paid that twice. With `--cache`, the second run takes 1.9 s and gives the same verdict.

This brings back one small part of the result cache that
[developer-velocity.md](../design/developer-velocity.md) defers to its appendix (D44). It does
not bring back the rest. That part keys results by declared inputs and is shared by CI. This one
keys them by the whole checkout and is never shared.

- **Key.** A digest of the checkout plus the connector run. The checkout part is the `HEAD` tree,
  `git diff HEAD --binary`, and the name and bytes of every untracked file Git does not ignore,
  listed from the top of the work tree. The connector part is its name, the program's path, size
  and modification time, the resolved config, its record kinds, its working directory and `PATH`.
  Any edit Git can see therefore reruns every connector. Outside a Git work tree, nothing is
  cached.
- **Outside the key.** Ignored files, tool versions reached through the same `PATH`, and the
  network. That is why the cache is opt-in and stays out of CI. Per-connector input declarations
  would allow finer reuse. They stay deferred until a connector other than `workspace` dominates
  the time.
- **Store.** One JSON file per key in `SEIKIKA_REPORT_CACHE_DIR`, else
  `$XDG_CACHE_HOME/seikika/report`, else `~/.cache/seikika/report`. Each file is written to a
  temporary name and then renamed. Only complete, successful results are stored. A failed run is
  always retried.
- **`--fixtures`** conflicts with `--cache`, because fixtures replace the connectors.
