---
date: 2026-11-23
commit: 69b0fd22aa
---

# Pin repair A/B (R4)

**Context:** `experiments/pin-repair-ab`, protocol 2

Fresh local subagents repaired a planted OpenFGA pull request (loganvolkers/openfga@7d89a566) adding a weekly workflow with seven actions as tags at ten sites, each pinned by SHA elsewhere in the fork. Arm A was Seikika's `report --baseline`, whose hints name each existing pin; arm B reviewdog 0.21.0 `-filter-mode=added`, over the same zizmor 1.32.0 and actionlint 1.7.12. Five runs per arm per round, all 20 correct; no run picked a wrong pin. **Found while building it:** the hint for `actions/cache@v5` named `actions/cache/restore`; fixed before any run (D01M84X4JDHXS98K89KN4AB0RCD). zizmor 1.32.0's `--fix=all` leaves unpinned `uses:` alone offline. **Round 1:** no win; calls 3 vs 4, read 6,054 vs 11,605, gate read 5,794 vs 7,850, all inside *W*. The runtime recorded no result for three of arm B's terminal commands. **Round 2**, registered with a measure that replays a run's commands to rebuild dropped results (validated: every recorded result it reached matched, 9 of 9): Seikika beat reviewdog on read, median 5,794 vs 18,300 with *W* 11,433; calls 2 vs 5 and gate read 5,794 vs 8,299 inconclusive. The win is narrow: read held by 1,073 characters over *W*, would have been inconclusive without the replay, and no hypothesis holds without reviewdog-3. All seven dropped results over both rounds were arm B's, each from a command that exited non-zero. Independently adjudicated (`ADJUDICATION.md`).
