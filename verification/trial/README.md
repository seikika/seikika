# Can a measurement outlive its original rule?

**Yes, within the meaning and scope of the facts actually measured.** A successful test run and a complete test selection are independent claims. A consumer can change either requirement without asking the producer to reinterpret its observations.

See the [design](../README.md) for the verification boundary.

## What ran

The Seikika maintainers ran two independently maintained upstream projects locally in disposable copies. This was an engineering trial, with simulated team decisions. Neither upstream team was asked to adopt a standard. No change was sent upstream.

| Project | Actual invocation on Linux | Observed counts |
| --- | --- | --- |
| [Pallets Click](https://github.com/pallets/click/tree/656c391b60c93f2cb052967f7e9c66a8d678900d), BSD-3-Clause | pytest 9.0.3 with upstream default selection, once via events and once via JUnit XML | 2,682 passed, zero failed, 24 skipped, one expected failure. Events also reported 31,000 deselections |
| [dtolnay itoa 1.0.19](https://github.com/dtolnay/itoa/tree/9339ca99a43c550b5ee36e2afe524d1c90413461), MIT or Apache-2.0 | rustc 1.97 and libtest on the upstream `tests/test.rs` target | 11 passed, zero failed, skipped or filtered |
| itoa with a local change | Same command after adding a negative-one formatting test | 12 passed |

The trial uses upstream sources under their licenses for local testing. It distributes our adapters, observations and public test keys. Click's default settings exclude stress tests. Its 24 skipped cases reported Windows-specific reasons. No Windows or stress run was performed. The Rust test target excludes benchmarks and doctests.

An early Python adapter attempt changed `sys.path` in the parent only. A subprocess ran an installed Click and failed `test_path_dash_no_byteswarning`. The corrected adapter propagates the checkout path to child interpreters. Both corrected runs agreed on common fields. That error is an example of why a signed source digest still requires review of the producer.

## The interoperability test

1. [A standalone Python producer](capture.py) hashed the Click tree, ran [one of two collectors](click_probe.py), checked the tree again and signed an in-toto statement using Python cryptography. No Seikika API, CLI or policy entered that path.
2. Seikika `measure` ran a [different adapter](itoa_probe.py) without reading a policy. It signed the Rust facts with a separate temporary key. The trial's Python implementation independently hashed both trees.
3. Only after collection did the consumer pack and install the [suite](suite.yaml) and [selection](selection.yaml) definitions. The installation was checked byte-for-byte. The consumer also changed a threshold from one to twelve. Twelve tests is a deliberately artificial boundary for this experiment. It says nothing about test adequacy.
4. The Rust verifier read both producers' receipts. [A separate Python check](crosscheck.py) verified the four Ed25519 signatures and reproduced all twelve fixture decisions using the OpenClauseSpec reference evaluator. The test inventory is a local fixture, with no independent external authority.

| Replay | Expected verdict | What establishes it |
| --- | --- | --- |
| Suite health with either collector | Pass | Both report successful selected tests and zero unexpected failures |
| Zero deselections via XML | Unknown | No count for excluded cases |
| Zero deselections via events | Fail | 31,000 cases excluded by the default selection |
| Team excludes the Click quick job from this obligation | Pass | Click explicitly marked inapplicable, itoa passes. The other roster still fails |
| Reuse exemption for another clause | Unknown | Its edition differs |
| Threshold raised to twelve | Fail | The original itoa receipt still reports eleven |
| Original receipt checked against edited source | Unknown | Digest mismatch |
| Recollect after adding the twelfth test | Pass | New digest and new evidence |
| Wrong suite, challenge, authority or missing evidence | Unknown in each case | A rejected observation cannot establish a violation or pass |

The assumed owners of both rules in this exercise are the Seikika maintainers. The exemption models disagreement about applicability. It does not prove a separate stress job ran. The suite rule deliberately makes no claim about ignored or unselected tests.

## Repeat it

From the `verification/` directory run `mise run replay`. [Saved observations](evidence/inventory.json) and [the harness](replay.py) are included. The deliberate failures are checked as expected results. To write individual JSON reports, supply a new output directory.

```sh
s=../target/verification/debug/seikika-verify
python3 trial/replay.py "$s" trial/evidence /tmp/seikika-reports
python3 trial/crosscheck.py ../openclausespec trial/evidence
```

The independent check needs PyYAML and cryptography. To repeat collection, supply a local Git clone containing the Click revision, the published itoa crate archive and a new output directory. Use Python 3.12, pytest 9.0.3, cryptography 50 and Rust 1.97. Only run trusted source with local credentials. The harness uses disposable local keys.

```sh
python3 trial/capture.py "$s" /path/to/click /path/to/itoa-1.0.19.crate /tmp/fresh-capture
python3 trial/replay.py "$s" /tmp/fresh-capture
python3 trial/crosscheck.py ../openclausespec /tmp/fresh-capture
```

## Maintenance cost and limits

The core needed no pytest, libtest, Click or itoa branches. Producers still had to handle the execution environment, result parsing and identity of the selected suite. The pytest XML collector omits unobservable deselections. Its expected-failure classification depends on pytest's XML convention. The Rust collector parses a specific libtest summary. These are narrow demonstration adapters for the pinned invocations. Adopting different runners requires validating those measurements against the same contract.

This trial shows reproducibility of a decision from supplied evidence. It cannot establish whether the declared selection was honest, whether uncollected tests exist, how an organization should authorize exemptions, or how much an independent team would spend maintaining the adapters. Those are the outstanding adoption risks.

## Can different producers share a rule?

Run `mise run replay` for the [JavaScript](debugger.yaml) and [Pod](token.yaml) trial as well. The Seikika maintainers own these experimental rules. Each starts as one local file. A second consumer installs both from a single data-only bundle. The [harness](transfer.py) checks exact clause bytes, every signed fact, the basis for each decision and the expected outcome on both sides. The fixture bundles the pin and public keys with its evidence for repeatability. Production consumers must obtain those independently.

| Input | Expected observation and decision |
| --- | --- |
| Clean module or a string containing debugger | Both linters report zero statements, pass |
| Two nested debugger statements | Both report two, fail |
| Invalid syntax | Neither parse establishes a count, unknown |
| Possible Biome suppression | The adapter withholds the count before either tool runs, unknown |
| JSON Pod with automatic token mounting disabled or enabled | A boolean false passes and true fails |
| Omitted Pod setting or string value | No boolean observation, unknown |

For debugger-count/v1 the unit is a complete single generated JavaScript module. The [collectors](probe.py) check the selected rule, diagnostic counts, file identity and completion. The suppression guard deliberately also excludes strings containing the marker. Four files reach each linter. This does not establish general rule equivalence. For pod-token/v1 the unit is a generated v1 Pod with a JSON spec. Only a literal boolean is measured. The collector cannot establish admission changes, inheritance or live cluster state.

For a fresh capture use Python 3.12, Node 24, ESLint 10.16.0 (MIT) and Biome 2.6.10 (MIT or Apache-2.0). Set ESLINT and BIOME to absolute executable paths. Use a clean temporary parent without inherited lint configuration. The tools stay external. Each collector gets a disposable key. Replay requires neither linter nor a signing key.

```sh
s=../target/verification/debug/seikika-verify
d=$(mktemp -d)
python3 -B trial/transfer.py "$s" capture "$d/fresh.json"
python3 -B trial/transfer.py "$s" replay "$d/fresh.json"
```

## When does sharing justify its cost?

Run `python3 -B trial/reuse.py ../target/verification/debug/seikika-verify` for a deterministic storage and substitution exercise. The [script](reuse.py) uses the same 14 synthetic observations and a few lines of hand-written Python as a local consumer. Both paths reproduce all decisions without invoking the linters. In this fixture the statements occupy 4,866 bytes as compact JSON, 6,170 as originally produced and 10,658 in compact signed envelopes. These sums exclude rosters, profiles, issuer keys, indexes and policy distribution. They do not estimate adoption time.

Changing a debugger count from two to zero reverses the local decision with loose JSON. A trusted digest of the cache catches the edit. The signed verifier rejects the modified receipt under the original public key. A trusted cache is a good choice within a single trust boundary. Individual signatures become useful when different producers issue observations independently and a consumer needs to verify a subset without trusting the intermediary. Neither method detects a dishonest authorized producer.

The open question is whether separate teams can maintain these contracts more cheaply than their current checks. Before claiming a DX benefit, use an independent reviewer and [benchmark procedure](../standards/MEASUREMENTS.md#comparative-benchmarks). Give fresh maintainers a repository, a second adopter and then a policy change. Include native checks with a trusted result cache. Record setup time, changed files, correct decisions, rejected stale evidence, work to onboard the second consumer and what breaks when a producer is replaced. Stop expanding the format if simple cache sharing delivers the same outcome at lower cost.

## Measure local replay time

Run `mise -C verification run benchmark` from the repository root with the Rust
toolchain, Python, PyYAML and cryptography (tested with 50.0.0). The command
builds the debug verifier, makes temporary signed receipts with a disposable
key and times the public `impact.py diff --roster` command. Each invocation
includes Python startup, two assessments and JSON output. Fixture generation
and checking the output happen outside the timed interval.

The [plan](../../benchmark/proposals.json) fixes the workload. Each subject
has eleven or twelve passing tests. Every tenth receipt is missing. The
[grader](benchmark.py) checks each decision, basis, receipt digest and the
transition totals before printing timings. Run
`python3 -B verification/trial/benchmark.py target/verification/debug/seikika-verify --controls`
to reproduce the [control results](../../benchmark/controls.json). The controls
include omitted and swapped subjects, incorrect reasons and missing digests.

A Linux run on a warm local filesystem gave these medians over three invocations.

| Subjects | Median time | Stayed passing | Became failing | Stayed unknown |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 141 ms | 40 | 50 | 10 |
| 1,000 | 714 ms | 400 | 500 | 100 |
| 5,000 | 3,310 ms | 2,000 | 2,500 | 500 |

These measurements describe synthetic local files with one signer. Production
storage, hardware and workload can change latency. The benchmark has no time gate.
