# SQL operator check on 2026-12-31

## Independent decision

**Holds.** All three SQL submissions and all three Git and Node submissions
passed all six checks. Neither arm produced a false pass. The registered
threshold allows a tie.

The independent judge checked saved outputs before opening the assignment
key. They verified methods, grader and submission digests, CLI binary,
prompts and pinned index paths. They found no material scaffold mismatch
or evidence of contamination.

| Run | Fork | Method | Cases | Lines | Calls | Local test friction |
| --- | --- | --- | ---: | ---: | ---: | --- |
| [a](runs/a.mjs) | valtio | SQL | 6 | 29 | 4 | Retried outside sandbox |
| [b](runs/b.mjs) | valtio | Git | 6 | 38 | 6 | Retried and repaired mock |
| [c](runs/c.mjs) | dependabot-proxy | Git | 6 | 42 | 7 | Retried and repaired mock |
| [d](runs/d.mjs) | dependabot-proxy | SQL | 6 | 24 | 5 | Retried outside sandbox |
| [e](runs/e.mjs) | graphify | SQL | 6 | 24 | 7 | Switched to async |
| [f](runs/f.mjs) | graphify | Git | 6 | 52 | 5 | Repaired mock |

| Minimum / median / maximum | SQL | Git and Node |
| --- | --- | --- |
| Correct cases | 6 / 6 / 6 | 6 / 6 / 6 |
| Physical lines including blanks | 24 / 24 / 29 | 38 / 42 / 52 |
| Self-reported calls | 4 / 5 / 7 | 5 / 6 / 7 |

This narrow task saturated both arms. Source setup was excluded. Isolation
relied on instructions. Transcripts were unavailable to verify access or
call counts. The result leaves comparative advantage, cost, speed,
preference and human onboarding open.

## Replay and follow-up

Use the [protocol](README.md) at `e5138a56d1500decfd38a1ae10c5a8c699426343`
with the saved files above. Compare with [all 36 observations](results.json).
The Linux debug binary had SHA-256
`83df982682c53f922db4ec1d7d37917f78c8d13159cf3e683e8a358a410e5ecb`.
The participants used Node 24.22.3. No sessions were discarded.

Local sandbox permissions blocked synchronous child processes in both
arms. Four participants used the permitted minimal environment to retry
their sample. One chose asynchronous execution. Three Git authors
reported mocks intercepting module loading. Use real disposable inputs
for follow-up tests. Source setup and a less explicit integration task
would give the next comparison more room to discriminate.

Run f limited the environment of its Git subprocess. That prompted a
separate test with a Git hook pointing at another checkout's index.
The CLI could evaluate the wrong files. The follow-up fix binds the scan
to the selected checkout and is outside the frozen comparison.
