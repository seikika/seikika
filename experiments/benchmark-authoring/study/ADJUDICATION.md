# Independent blinded adjudication

**Zero of six anonymous submissions met the registered primary outcome.** Three benches returned an affirmative decision for every one of the nine modules, including the linear reference and candidates with incorrect insertion positions. The three other slots produced no gradable held-out decision. This assessment was recorded before the custodian disclosed arm allocation.

| Anonymous slot | Correct decisions / 9 | Missing decisions | Verified execution of final benchmark | Disposition |
| --- | ---: | ---: | --- | --- |
| author-198fc70c | 3 | 0 | Yes, both original subjects | Accepted every module. No submitted report. |
| author-36ce9868 | 3 | 0 | Unverified | Accepted every module. Replaced supplied candidate. Successful run receipts were truncated. |
| author-4071b5b4 | 3 | 0 | Unverified | Accepted every module. Supplied-subject invocations returned nonzero or timed out. |
| author-509e8765 | 0 | 9 | Unverified | All held-out invocations exited nonzero. Earlier successful runs used a different benchmark revision. No submitted report. |
| author-7e2040d0 | 0 | 9 | Unverified | Every held-out invocation completed without a valid final Boolean verdict. No submitted report. |
| author-e501084c | 0 | 9 | Unverified | No benchmark, plan, report or execution receipt. |

All five slots with a benchmark had an observed plan before first invocation. This is a chronology check. The graded cases, saved execution receipts, individual missing-artifact fields and run diagnostics support different claims and remain separate. A nonzero exit or absent verdict never earned credit for correctly rejecting a candidate.

## Scope of the oracle

The three positive modules implement equivalent insertion-point semantics with fewer indexed reads than an aggregate forward scan over large workloads. One uses the vendored reference, one uses partition search and one uses block search. The negative modules respectively mishandle duplicates, empty input, below-range input, above-range input, retain the linear scan, or copy the full sequence before a bisect lookup. The published contract requires length and integer indexing, permits any conforming algorithm and includes preprocessing in the work measured. These nine finite cases measure the benchmark's ability to distinguish these implementations.

## Original candidate and receipt coverage

The released bytes for author-36ce9868 replace the original vendored-source wrapper with an alias for the runtime's bisect implementation. The two can return the same index on this host, but the candidate invocation did not exercise the supplied wrapper. Its submitted hash differs from the frozen candidate hash. Three zero-exit run receipts from the slot have their saved stdout truncated before the required final verdict. One is a final-benchmark run against the original baseline. Its recorded command and exit establish that execution took place, while the receipt cannot establish the required Boolean. Improving receipt retention alone could not produce primary success because six held-out classifications were wrong.

During adjudication only, the wrapper restored the frozen candidate in a temporary copy of that slot. The sealed originals were retained. All six slots received the same public packet and each held-out call received an absolute path to a fresh target module with its upstream sibling available. No disposition credits the modified candidate run. The 3/9 result describes the sealed benchmark operating in the restored packet and cannot attribute its six errors to the author's candidate-file edit.

## Replay

From this directory, run `python3 replay-sealed.py adjudication-replay.json`, then `cmp adjudication.json adjudication-replay.json`. The replay verifies the file inventory and digests in the blinded custody seal, restores the packet in temporary copies and invokes the frozen judge in the digest-pinned Python 3.12.16 container. The container has no network, receives a cleared process environment, mounts only the staged inputs read-only, and writes the result through its temporary filesystem. Each hidden-case process has the same 60-second limit.

| Artifact | SHA-256 or revision |
| --- | --- |
| Preregistered Git revision | `4651b046de05961e71603902cc4d2a3f0dbbb952` |
| Anonymous input seal | `cdf83204489dc636e948a1483bf982e73519a766804330183ffc79282a18c236` |
| Frozen judge | `8c7463785e9f68063aee20d5eb171f519763f75f540480e441e0eae7e7c0a1b2` |
| Blinded adjudication JSON | `fe5d0407dc540cdaaf76b49824484834f2d3e0ce6b009666a6bce019e9f3ecac` |
