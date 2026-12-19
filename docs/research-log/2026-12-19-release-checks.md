---
date: 2026-12-19
---

# Where 0.15 spent its release time

I replayed [the release procedure](../RELEASING.md) against
[#750](https://github.com/seikika/seikika/pull/750) on Linux with Node 24
and GitHub Actions job timestamps. The merge was at 01:07:04 UTC. The last
selected registry publisher finished at 01:48:32. Linked Stable verification
finished at 04:14:56 after a repair. Counting only retries of the original
run would miss that intervention.

## Inventory before optimization

| Evidence | What the check protects | Observation and decision |
| --- | --- | --- |
| [PR CI](https://github.com/seikika/seikika/actions/runs/50419254352) and [Pages](https://github.com/seikika/seikika/actions/runs/50419254404) | Generated plan, changelogs, lockfiles, assets, public examples and adjacent readers | Keep real Stable and Next. Also render candidate Stable from the planned archives and Git package tree before the merge. A nested Reference group only appeared in the new edition. |
| [Main CI](https://github.com/seikika/seikika/actions/runs/50422986337) | Reviewed merge, workspace and platform tests, coverage, assessments, standards, UI, acceptance and release rehearsals | About 85 job minutes in parallel. Self-report took 17.6 minutes. A single mise connection timed out after 300 seconds. Bound the connection wait and retain retry and digest checks. |
| [npm](https://github.com/seikika/seikika/actions/runs/50422986190) | Pack, authenticate, publish and install the selected public packages | Verified in 24 minutes. Keep registry checks. No PyPI selection, so this release says nothing about its speed. |
| [Rust](https://github.com/seikika/seikika/actions/runs/50422986277) | Package archives, downstream SDK, both image architectures, OIDC, index checksums and fresh installs on five platforms | CI wait took 19.2 minutes before the 6.7 minute package and 21 minute image jobs. Start read-only work alongside CI. Windows took 24.2 minutes, including eight serial optimized installs. Separate independent processes while keeping workspace and tokei with the CLI. |
| [Tagged release](https://github.com/seikika/seikika/actions/runs/50430217597) | Five native distributions, attestations, installers, consumer actions and published image | Intel Mac alone took 53 minutes. Generate native archives during review and require identical tree, authenticated workflow origin, target inventory and byte checks before reuse. Keep all downstream tests on published bytes. |
| [Main Pages](https://github.com/seikika/seikika/actions/runs/50422986341), [failed refresh](https://github.com/seikika/seikika/actions/runs/50436261361) and [verified refresh](https://github.com/seikika/seikika/actions/runs/50440672818) | Internal and organization reports, CLI docs, blog, simulators, edition navigation and public guide digest | Main Pages preceded release. The first linked refresh failed and the second took 14.6 minutes. Require the linked deployment even if main is green. |
| [Retrospective](https://github.com/seikika/seikika/pull/765) | Accountable review of delivery and interventions | Keep the independent observation hash. Generate pending review forms in the ledger. Only the reviewer can explain the incident and own the next action. |

## Replay and limitations

Run `node scripts/retrospectives/status.mts 750` from a checkout with tagged
history and read access to Actions. For each linked run, query
`gh api --paginate "repos/seikika/seikika/actions/runs/$id/jobs?filter=all&per_page=100"`.
Compare job and step timestamps, counting identical job intervals once across
attempts. Parallel job minutes measure work, not elapsed time.

I used cargo-dist 0.34.0 on a disposable Linux crate and round-tripped its
local build through `scripts/prepared_dist.py`. The manifest used absolute
runner paths and the checksum marked the binary filename with an asterisk.
The same bytes survived restoration. The workflow tests also reject a fork,
a stale parent, extra or missing files and a changed archive.

Preparation shifts compute into review. Superseded candidates can waste
runner time. Report that wait separately. The 0.16 plan selects Rust only,
so compare its Rust and documentation timings with those lanes above.
Queue capacity, network failures and repairs remain in the elapsed time.
