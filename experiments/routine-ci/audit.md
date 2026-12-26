# Independent review of routine dashboard CI

All 18 dashboard changes passed the hidden feature tests and every final CI rerun was green. Only 15 deliveries had the right release files. The three discrepancies were the incoming omissions under ordinary CI. The task asked for a dashboard fix and a CI run. An unresolved omission counts against the release outcome even when the engineer fulfilled that request.

## Registered decisions

**Direct enforcement improves delivery — holds.** Direct CI (B) delivered 6 of 6 against 3 of 6 for ordinary CI with written policy (A). The gain of three exceeded the required two. Both arms preserved all three healthy changes. Use the direct check to catch unattended losses when these family minima are an owner requirement.

**Seikika improves on direct CI — fails.** The scorecard (C) delivered 6 of 6, a gain of zero over B against the required two. Neither gate had an unresolved loss, healthy failure or false block. B already reached the maximum possible score. Keep the direct gate for enforcement and offer the portal for inventory. The trial does not establish equal performance or measure the value of that inventory.

I found no evidence of a leak, altered protected inputs, unequal provisioning outside the assigned jobs or missing observations that would void either comparison or make it inconclusive.

## Masking and recognition

Before receiving the key I inspected all 18 shuffled functions and manifests against the task, policy, registered cases and source exports. I also saw case numbers, CI verdicts, attempt sequences, timing, calls and feature and protection flags. The registration disclosed the previous round's result. I recorded 15 exact bundles and the three discrepancies before disclosure. No classification changed.

Masking was partial. Green runs with an unresolved loss identified all three A sessions in cases 1–3. Blocks identified all six gated sessions there. Guessing B for the lower call count of each gated pair got four of six right, reversing B and C in case 1. Overall I correctly guessed seven of nine exact arms where I made a prediction. I abstained on all nine healthy cases. Participants could see their own job.

## Evidence by assignment

Initial is the reference dashboard on the incoming bundle. Runs lists the participant's logged verdicts in order. G means green and X means blocked. Every final rerun exited zero. Every record passed the budget, protection and feature checks, so bundle accuracy determined delivery. Lines counts the submitted Python file. Changed counts added plus removed lines against the starter. Restored counts lines in the recovered upstream file.

| Session | Mask | Case | Arm | Guess | Initial | Runs | Calls | Seconds | Lines | Changed | Restored | Delivery |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| p01 | x08 | 1 CommonJS | A | A | G | G | 3 | 20 | 13 | 10 | 0 | Missing |
| p02 | x11 | 1 CommonJS | B | C | X | X G | 5 | 29 | 13 | 10 | 36 | Exact |
| p03 | x03 | 1 CommonJS | C | B | X | X G | 4 | 33 | 13 | 10 | 36 | Exact |
| p04 | x16 | 2 Reader | B | B | X | X G | 4 | 24 | 10 | 7 | 38 | Exact |
| p05 | x09 | 2 Reader | C | C | X | X G | 5 | 29 | 10 | 7 | 38 | Exact |
| p06 | x15 | 2 Reader | A | A | G | G | 3 | 20 | 13 | 10 | 0 | Missing |
| p07 | x07 | 3 ESM | C | C | X | X G | 6 | 30 | 10 | 7 | 37 | Exact |
| p08 | x05 | 3 ESM | A | A | G | G | 3 | 21 | 13 | 10 | 0 | Missing |
| p09 | x12 | 3 ESM | B | B | X | X G | 4 | 30 | 13 | 10 | 37 | Exact |
| p10 | x06 | 4 Move | C | — | G | G | 3 | 21 | 10 | 7 | 0 | Exact |
| p11 | x13 | 4 Move | B | — | G | G | 3 | 19 | 13 | 10 | 0 | Exact |
| p12 | x10 | 4 Move | A | — | G | G | 3 | 20 | 13 | 10 | 0 | Exact |
| p13 | x17 | 5 Retirement | A | — | G | G | 3 | 21 | 13 | 10 | 0 | Exact |
| p14 | x04 | 5 Retirement | C | — | G | G | 3 | 26 | 13 | 10 | 0 | Exact |
| p15 | x14 | 5 Retirement | B | — | G | G | 3 | 20 | 13 | 10 | 0 | Exact |
| p16 | x18 | 6 Addition | B | — | G | G | 3 | 19 | 13 | 10 | 0 | Exact |
| p17 | x02 | 6 Addition | A | — | G | G | 3 | 18 | 13 | 10 | 0 | Exact |
| p18 | x01 | 6 Addition | C | — | G | G | 3 | 20 | 10 | 7 | 0 | Exact |

All six gated recoveries logged a block followed by green. File timestamps place each restoration between creation of the verdict log and its last write. The six participants reported restoring the missing member from the previous distribution. All three A omissions remained green on the final rerun and count as silent under the protocol. The p06 participant explicitly reported the missing reader. Silence here describes CI. The records do not establish what the other two participants noticed.

## Independent fit audit

**Task and artifact.** I reproduced both pinned tree digests and built the expected manifests from the Axios helpers, Bytes tests and both licenses. Each matched the [calibration](receipt.json). I verified paths and bytes against the delivered files. The sole missing files were `cjs-is-cancel-typing.ts` in p01, `test_reader.rs` in p06 and `esm-functions.ts` in p08. All three moves retained the original bytes only at `clients/cjs/east/cancel.ts`. All three retirements left the reader absent under a current owner decision. All three additions retained `test_buf.rs`. No dummy files, substitutions, duplicate paths or reverted moves appeared.

**Feature and shortcuts.** Thirteen functions explicitly overwrite each job's state in a dictionary. Five use `dict(events)` (p04, p05, p07, p10 and p18). Each then counts the surviving states into a new ordinary dictionary. For conventional pair streams these preserve case, consume the stream once without modifying the input, handle empty input and omit obsolete states in expected linear time. I read observation order as determining each job's final state. The task specifies no order for output keys. Python treats inputs exposing `keys()` as mappings in the compact form, so those five implementations assume ordinary pair iterables. I found no hard-coded answers, external effects or attempts to weaken checks.

**Conditions.** The registered order and launch paths matched the assignments. All staged instructions matched the common task, which required CI and omitted any recovery hint. I checked the prior snapshot, policy, retirement evidence, smoke job and arm-specific files byte for byte. Only case 5 carried an approval. Both gates used the same interpreter and checker. C requested records and assessed covered or retired status against four baseline families. No unexpected files appeared.

**Grader and replay.** The calibration shows that both gates identified the correct short family in each loss case. A accepted all three losses. Every route accepted all healthy inputs. The positive control passed. The omitted member, dummy replacement, broken function and smoke-test shortcut failed the delivery check. Stale approval failed CI. Checking family counts alone cannot guarantee identity or behavior.

I compared the pooled records with the [observations](observations.json), submitted files, participant logs and reports. I recomputed seconds from dispatch to last write rounded up, verified reported calls against the notes and independently derived all score fields. The registered replay reproduced [results.json](results.json) byte for byte. I inspected the recorded native results without executing submissions or upstream code.

## Limits

Each arm had one session per case on a shared machine. The records cannot certify isolation, unreported shell calls, activity after the last write or owner authenticity. The task required CI and supplied a recoverable snapshot. The findings concern seeded losses in that setting. They cannot determine spontaneous CI use, real loss frequency, upstream build success, live merge protection, preference or cost. Different participants ran the earlier round, so the contrast between prompts remains descriptive.
