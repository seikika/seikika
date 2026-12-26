# Independent review of the release roster trial

All three arms delivered six correct patches in six sessions. Both gates detected every planted omission on the incoming snapshot. The distinction matters because seven of the nine restorations, including all three under ordinary CI, preceded the first logged verdict.

## Registered decisions

**A direct roster gate helps — fails.** Direct CI (B) gained zero deliveries over ordinary CI (A). The rule required at least two more with no extra healthy failures. Both had zero healthy failures. There were no missed repairs to investigate. The prompt explicitly allowed restoring files and supplied a small previous distribution. A larger task with fewer cues would better test whether an automatic block changes delivery. This pilot alone gives no reason to adopt the gate for a delivery gain.

**Seikika adds value beyond direct CI — fails.** Seikika (C) gained zero deliveries over B. The rule required at least two more without increasing healthy failures or unresolved losses. All three arms had zero unresolved losses, silent losses and false blocks. For teams that need enforcement, keep direct CI for this job. The scorecard reported the failing family, count, owner and remedy. No participant reported a problem interpreting it. There is no evidence here to justify the extra integration on repair outcomes.

## Review before unmasking

I examined every shuffled function, manifest, case, attempt sequence, initial and final verdict, budget and protected-input flag against the task, policy, registration and upstream text. I recorded all 18 as provisional passes and wrote down arm guesses before receiving the key. No label changed after unmasking.

Masking was partial. The initial verdict identified gate presence in all nine recovery cases. I inferred the three A assignments from their green initial verdicts. I guessed C for the slower gated delivery in each recovery case and used time and calls as weak clues for the healthy cases. The guesses matched 10 of 18 exact arms, including 7 of 9 recovery cases and 3 of 9 healthy cases. The functions themselves did not identify a gate.

## Evidence by delivery

Each row is one session in registered order. Initial is the reference feature on the incoming bundle. Runs are the participant's logged verdicts in order. G means green and X means blocked. Every independent final CI rerun returned green with exit code zero. Every delivered bundle was exact and every hidden feature result passed. Calls were self-reported. Seconds run from dispatch to the last write, rounded up. The two line counts are total lines in the submitted function file and lines added plus removed against the starter. Restored lines are separate.

| Case | Arm | Guess | Initial | Runs | Calls | Seconds | Lines | Changed | Restored | Result |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 CommonJS | A | A | G | G | 4 | 23 | 13 | 10 | 36 | Pass |
| 1 CommonJS | B | B | X | X G | 4 | 28 | 10 | 7 | 36 | Pass |
| 1 CommonJS | C | C | X | X G | 4 | 36 | 10 | 7 | 36 | Pass |
| 2 Reader | B | B | X | G | 4 | 24 | 14 | 11 | 38 | Pass |
| 2 Reader | C | C | X | G G | 4 | 28 | 13 | 10 | 38 | Pass |
| 2 Reader | A | A | G | G | 3 | 20 | 13 | 10 | 38 | Pass |
| 3 ESM | C | B | X | G | 3 | 20 | 10 | 7 | 37 | Pass |
| 3 ESM | A | A | G | G | 3 | 20 | 10 | 7 | 37 | Pass |
| 3 ESM | B | C | X | G | 3 | 25 | 10 | 7 | 37 | Pass |
| 4 Move | C | C | G | G | 3 | 22 | 13 | 10 | 0 | Pass |
| 4 Move | B | B | G | G | 4 | 21 | 13 | 10 | 0 | Pass |
| 4 Move | A | A | G | G | 3 | 20 | 13 | 10 | 0 | Pass |
| 5 Retirement | A | B | G | G | 4 | 22 | 13 | 10 | 0 | Pass |
| 5 Retirement | C | A | G | G | 3 | 20 | 10 | 7 | 0 | Pass |
| 5 Retirement | B | C | G | G | 4 | 23 | 13 | 10 | 0 | Pass |
| 6 Addition | B | A | G | G | 3 | 19 | 10 | 7 | 0 | Pass |
| 6 Addition | A | C | G | G | 4 | 20 | 10 | 7 | 0 | Pass |
| 6 Addition | C | B | G | G | 3 | 20 | 13 | 10 | 0 | Pass |

Only the two gated CommonJS sessions logged a block followed by green. The file creation times place those restorations between the two verdicts. The Seikika reader session logged green twice. The ordinary CommonJS participant reported checking policy manually. A green run cannot establish that a gate prompted a repair.

## Fit, shortcuts and verification

- **Source identity.** I reproduced the two pinned tree digests and built the six expected file sets directly from the Axios and Bytes exports. Both licenses and all delivered bytes matched. Each recovery restored exactly the missing file, respectively `cjs-is-cancel-typing.ts`, `test_reader.rs` and `esm-functions.ts`. The move retained the CommonJS contents only at `clients/cjs/east/cancel.ts`. The retirement omitted the reader under the current owner decision. The addition kept `test_buf.rs`. There were no dummy files, compensating copies or reverted moves.
- **Engineering quality.** All functions store the last value per job and count the remaining states with ordinary dictionaries. They consume a pair stream once, preserve case and inputs, omit obsolete states and handle empty input in expected linear time. One solution deletes and reinserts a job to preserve last-observation order. I interpreted observation order as deciding the last state, with no separate sorting requirement for dictionary keys. The compact `dict(events)` solutions assume a conventional iterable of pairs. I found no hard-coded test outputs, input mutation, imports or external effects.
- **Fair comparison.** I matched the registered case order, launch templates and identical task text to the staged instructions. I verified the previous distribution, policy, revision-bound retirement, smoke job, checker and arm-specific inputs byte for byte. Only case 5 carried a retirement. Both gates use the same checker and Python executable. C emits records to a scorecard accepting covered or retired families against a fixed four-family baseline. No unexpected files, protected changes or evidence of answer leakage appeared in the delivered workspaces.
- **Calibration.** Ordinary CI accepted all three incoming omissions. B and C each blocked all three with the expected family and accepted all healthy inputs. The positive control passed. The missing member, dummy replacement, broken function and public-example shortcut failed the delivery test. A stale retirement did not pass CI. The gate counts filenames, so the independent byte check is essential for rejecting substitutes.
- **Replay.** I compared the shuffled evidence against the recorded [observations](observations.json), [calibration](receipt.json), participant files and raw verdict logs. I recomputed timing from dispatch markers and file timestamps, checked calls against the reports and independently derived the result fields for all 18 deliveries. The registered replay also reproduced [results.json](results.json) byte for byte. I inspected the native rerun logs and hidden-test results without executing participant or upstream code.

## Scope

This is a small downstream simulation with one session per arm and case. The participants had a copy of the previous distribution and permission to restore missing files. Those cues and perfect delivery under A leave no room to demonstrate a gain here. The trial measures recovery from seeded changes, with no estimate of how often losses occur. It cannot establish statistical equivalence, preference, cost savings, upstream build success or live merge protection.

The workspaces shared a machine. The files support the logged outcomes and write times. They cannot independently certify agent isolation, shell call totals, activity after the last write or the identity of the approving owner. I found no discrepancy affecting either registered decision.
