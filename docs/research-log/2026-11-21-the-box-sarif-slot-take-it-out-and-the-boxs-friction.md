---
date: 2026-11-21
commit: 5da2547d3a
---

# The box: SARIF slot, take-it-out and the box's friction

Built and checked on this repository and the A/B's fork copies. **SARIF slot:** `parse: sarif` reads results, the tool's own `…severity` property, inline `suppressions` and `artifacts`. Moving the `github-actions` kit's zizmor job from its JSON fitting to `--format sarif` left this repository's ratchet results identical. The `semgrep` kit through SARIF found 104 suppressed findings in 33 PostHog files, the same as its fitting. The 22-against-19 difference recorded earlier was two different trees (a synthetic commit had removed three matches); on one tree SARIF and JSON both give 22. **Take-it-out:** every lint record carries `command` and `via`. `scripts/take-it-out.py` reruns each command alone and counts findings independently: 15 records on this repository, 33 from the semgrep kit on PostHog, no mismatches. **Compact baselines:** Codex's file-size baseline went from 174 KB (5,186 lines) to 30 KB (1,163); a new clean file leaves `--ci` matching; the four gate cases still pass. **`--against HEAD~1`** on the rerun's PostHog copy named the two files the last commit regressed, in 18 s. `seikika campaign --portal`, `seikika connector records`, `seikika vendor`, and `-o standard` (this repository now commits `portal/STANDARD.md`, checked in CI) were each run here. Running gitleaks over this repository was refused by the session's permission policy, so a secrets scanner is not yet in the box
