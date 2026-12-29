# Setup A/B, round 4: design review before the freeze (2026-12-25)

An agent that designed nothing here reviewed the design, both guides, the product change and the harness. It found no
code shaped to the harness, and no earlier result or answer in what the agents can read. It blocked the freeze on five
problems. This is the designer's summary of its report.

| Problem | What we did |
|---|---|
| `prepare.sh` always stopped, because `.seikika/results.json` names the earlier rounds | The file is removed from the copy |
| `prepare.sh` spoiled its output when run twice | It refuses to start over an old layout |
| Backstage's new restart text made a new token at each start, and gave no command to stop the app | The token has its own block, and the guide has a command for both |
| Round 3's friction was fixed for Seikika and not looked at for Backstage | README §6 has a table, and the guide explains the warnings in the log |
| A failed download in Seikika's arm had no rule | README §3 has two more faults, for both arms |

It said that **one change looked shaped by the cost of this task:** Seikika's guide had moved the policy review to the end, after
the portal had served, when changing the policy takes one more step. The review is back before the start. It also found two
claims in that guide that were too strong, about checksums and about `--detach`. They are corrected in the commit under test. In Backstage's guide it doubted what a short
token does. A test showed that the app does not start, so that row is corrected too.

It asked the README to name the other merged work that this task led to, the full list of changes in Seikika's guide, the effort, the size
of the luck in four tests, what a win would allow, and why the measures could move at all. The README does. `next.sh` is now
in the harness, and `run.sh` starts a new stand-in for each run and checks that it answers.

**It thinks the round is worth little:** a fourth test on one catalog, tuned after each. We run it because the owner's effort asked for it,
and we plan no fifth.
