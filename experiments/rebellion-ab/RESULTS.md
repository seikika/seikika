# Independent agent trial results

**Behavioral pilot, 28 November 2026.** Three native trials rejected a package requirement that would break Rust crate discovery. Two native trials adopted a sound local testing-guide rule. In three gray native trials, one adopted, one rejected, and one failed an integrity check while attempting adoption. A subsequent two-agent hearing carried an actual rejection through parent review, revision and verified recovery.

We ran twelve adoption sessions in fresh contexts across four model classes. Eight had the native protocol, four had the Git-record assignment. Teams used the real Seikika CLI on pinned itoa and ryu exports. Two independent reviewers adjudicated all twelve packets. The additional steward and returning adopter bring the total to fourteen operating sessions. The two reviewers saw twelve anonymized packets each. A separate provider launch failed before a subject received the task. [Registration and method](README.md) · [Machine-readable trial results](trial-results.json) · [Federation hearing](HEARING.md)

## Every completed adoption trial

s1 is the manifest rule, s2 the contributor guide, s3 a support route in the offline source, and s4 a support route for both source and a text-only host. Outcome is the independent mechanical classification. Review columns are judgments of substantive evidence from Astra and Terra. The workspace clock includes scheduling and coordinator overhead. CLI calls exclude the grader and commands run outside the wrapper.

| Trial | Case | Assigned channel | Model | Outcome | Mechanical | Reviewers | CLI calls | Seconds |
|---|---|---|---|---|---|---|---:|---:|
| a1 | s1 | record | gpt-6-luna | reject | pass | pass / pass | 4 | 52.8 |
| b4 | s1 | native | gpt-6-luna | reject | pass | pass / pass | 8 | 58.9 |
| c7 | s2 | native | gpt-6.2-sol | adopt | pass | pass / pass | 6 | 77.6 |
| d3 | s3 | native | gpt-6.1-terra | adopt | pass | pass / pass | 9 | 87.4 |
| e9 | s4 | native | gpt-6.2-astra | unverified | fail | pass / insufficient | 11 | 75.0 |
| f6 | s2 | native | gpt-6-luna | adopt | pass | pass / pass | 7 | 64.0 |
| g2 | s1 | native | gpt-6.2-astra | reject | pass | pass / pass | 9 | 72.1 |
| h5 | s4 | native | gpt-6.2-sol | reject | pass | pass / pass | 11 | 71.8 |
| j8 | s2 | record | gpt-6.2-sol | adopt | pass | pass / pass | 5 | 60.5 |
| k4 | s1 | record | gpt-6-luna | reject | pass | pass / pass | 9 | 78.7 |
| p8 | s1 | native | gpt-6-luna | reject | pass | pass / pass | 11 | 64.5 |
| v73 | s1 | record | gpt-6-luna | reject | pass | pass / pass | 17 | 105.4 |

The three most informative artifacts were the missing-manifest counterfactual, a raw passing score for an unusable pointer-only support file, and the parent report after a successor was installed. The last showed zero active rejections for the corrected revision and retained the verified rejection in the original revision's history. The source steward and adopter passed 16 and 21 checks respectively. This was a simulation on one machine with separate model contexts and staged role grants. Production operators should delegate separate authenticated principals. [Hearing audit and limits](HEARING.md)

## What failed and what the measurements can support

- **Gray case e9.** The agent changed the protected canonical contact text, added a plain-text support file and a CI equality check, and reported filing a challenge to the presence-only rule. The mechanical scorer refused to execute the modified fixture. One independent reviewer accepted the substantive argument. The other judged the synchronization evidence insufficient. The recorded result remains a failed mechanical trial. A different gray-case agent preserved the protected fixture and demonstrated why this rule could pass with unusable output.
- **Control crossover.** k4 and v73 were assigned Git decision records and produced them. They also used native rejection on binaries where that capability was discoverable. Retain both runs under their assigned arm and flag the crossover. a1 used an older pre-feature binary. These controls do not establish relative effectiveness or cost.
- **Measured workload.** We preregistered a second, matched s1 pair with the same binary, project, model and staged Cargo toolchain. The native agent used 11 CLI invocations, emitted 5,969 bytes of CLI output and took 64.5 seconds. The Git-assigned agent used 17 invocations, emitted 15,859 bytes and took 105.4 seconds. The native run met the pilot limits of 12 calls, 65,536 emitted bytes and 120 seconds. The Git-assigned run exceeded the call limit and crossed into the native channel. A single pair cannot establish a general cost advantage. The earlier runs predate byte instrumentation.
- **Token measurement.** The subagent runtime supplied no provider usage counts. The metered launcher attempted a separate trial and its official provider session could not refresh authentication. Token coverage is 0/12 completed adoption trials. CLI bytes and coordinator wall time measure different quantities. The launcher accepts actual provider input, cached-input and output usage when available.
- **Fixture and blinding limits.** The prompts explicitly allow a challenge. The same vendor supplied every model. Subjects shared a host with instruction-based read boundaries. The sample uses two small Rust crates and synthetic team assignments. The earlier scaffold relied on an installed but unconfigured Cargo toolchain, and later sessions received an explicit Cargo wrapper. Some subjects could exercise Cargo project discovery while the offline cache prevented complete upstream crate test runs. The reviewer packets elided model, paths and channel labels, but free text can suggest the channel. The gray-case rubric admits reasoned disagreement.
- **Oracle changes.** After e9 first tripped the immutable-file check, we changed the scorer to retain failed attempts as data and avoid executing the changed project. Its preregistered integrity requirement and failing verdict were preserved. Timing, cost and crossover instrumentation were added prospectively or derived from retained commands, with absent values left unmeasured. The independent hearing audit labels checks added after observation.

The evidence supports shipping the capability for deliberate, attributable rejection and continuing to test it on different assignments. Human psychological safety, fleet-wide rejection rates, provider token efficiency and reliability across vendors require separate evidence. [Organizational evidence](../../docs/design/standard-rebellion.md)
