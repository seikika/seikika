# Seikika Core and seikika-verify

See [the registry guide](REGISTRY.md) to install the verifier or use the Rust library.
This Rust workspace builds independently. The library consumes bytes and a
trust decision. The CLI adds local files, processes, signing and distribution.
A [portal](../integrations/portal/README.md) can consume the resulting decisions.

A team writes one requirement alongside its code. A local command measures facts. Anyone who trusts those facts can check the same rule, even if they use a different runner.

```text
    repo A                                      repo B
  tests.yaml ───────── bundle + SHA-256 ─────▶ identical tests.yaml
  unittest                                        libtest
     │                                               │
     └── signed counts ─────┐      ┌── signed counts ┘
                            ▼      ▼
  team-owned roster ─────▶  assess  ◀──── team's chosen tests.yaml
                              │
                 one decision per expected repo
```

The useful boundary is between **what a measurement means** and **how a team obtains it**. No organization setup is needed for the first check. A team, product group or organization can independently assess overlapping sets of the same receipts. Each chooses its own roster, edition and trusted producers. There is no mandatory global policy or hierarchy.

## Product standards

[Check the UI, CLI disclosures and signed professional reviews](product/README.md).
The product team decides which examples to adopt. CI checks them with the same
verifier used by downstream consumers. A professional review is required to
approve new examples. CI exercises the review mechanism with disposable keys.

## Who owns what

[Read the pinned Click and itoa trial](trial/README.md). The important change was separating two questions. A selected suite can pass while thousands of collected cases were excluded. Different measurements can answer one question with confidence and leave the other unknown.

| Boundary | Owner | Output |
| --- | --- | --- |
| [Standard](core/src/standard.rs) | Rule author | Six fields identifying the obligation, evidence contract and tests |
| [Measurement](core/src/measurement.rs) | Producer | Statement about a named snapshot with typed facts and optional scope and challenge |
| [Verification](core/src/verification.rs) | Consumer | Decision for every expected subject under one exact clause edition |

The Rust library [seikika-core](core/src/lib.rs) supports verification directly from bytes and caller-supplied trust. `verify` and `Report::assess` use the same validation path. Producers can use `Measurement::bind` without a clause. The CLI owns command execution, file snapshots, key files, package delivery and roster resolution. A Python producer in the trial needs none of these implementations.

## Try it

Use Rust 1.97, Python 3.11+, mise and a POSIX environment. Review and trust [mise.toml](mise.toml) before running tasks. From the Seikika root, prefix any task below with `verification:`, as in `mise run verification:build`. From this directory or a standalone checkout, use the short names.

```sh
mise run build
mise run check
mise run meta
mise run replay
mise run demo
```

`mise run check` runs Rust formatting, Clippy, workspace tests, local clause
governance and a request-binding test. `mise run meta` also needs the reviewed
[OpenClauseSpec reference](../openclausespec/) and PyYAML.

`mise run replay` checks 13 scenarios against real signed evidence already in the checkout. It also verifies 14 signed [JavaScript and Pod observations](trial/README.md#can-different-producers-share-a-rule) before and after installation. Replay needs no upstream repository, linter, pytest installation or signing key.

`mise run demo` creates two disposable project directories and two independent signing keys. A deliberate Python test failure in the middle is expected. [The demo](examples/demo.py) checks the following sequence and asserts the installed clause has identical bytes.

| Event | Pricing · Python | Billing · Rust | Docs | Team |
| --- | --- | --- | --- | --- |
| Billing has no receipt | pass | unknown | exempt | unknown |
| Both producers report | pass | pass | exempt | pass |
| Pricing source changes | unknown | pass | exempt | unknown |
| Rerun detects regression | fail | pass | exempt | fail |
| Repair and remeasure | pass | pass | exempt | pass |

## Start locally

```sh
s=../target/verification/debug/seikika-verify
work=$(mktemp -d)
"$s" run standards/tests.yaml examples/python --save "$work/receipt.json" -- python3 -B examples/unittest_counts.py
"$s" verify standards/tests.yaml examples/python "$work/receipt.json" --json
```

`run` invokes only the command after `--`, from the caller's working directory. The adapter gets `SEIKIKA_SUBJECT` (absolute path) and `SEIKIKA_NAME` (default `.`). It writes diagnostics to stderr and one JSON observation to stdout.

```json
{"predicateType":"https://example.org/evidence/test-counts/v1","predicate":{"passed":1,"failed":0,"skipped":0}}
```

Zero adapter exit means measurement completed, even with failed tests. Nonzero or malformed output means unknown. The CLI snapshots the subject before and after the command. It refuses to record changed input or place receipts inside the measured tree. Use a fresh receipt path per invocation. Never select a previous success as a fallback for a failed run.

`verify` needs no adapter or network. It compares the statement to a freshly hashed subject and the selected clause. The JSON report identifies the exact clause edition, expected digest, receipt digest, observed facts, verdict and gaps. A stricter threshold can reuse the original facts without rerunning a tool. A new meaning for those facts needs a new predicate type.

## Measure once without a clause

The following commands build on the local example. A producer can finish before the consumer has even written the standard.

```sh
"$s" measure examples/python --scope default --save "$work/observation.json" -- python3 -B examples/unittest_counts.py
"$s" verify standards/tests.yaml examples/python "$work/observation.json" --scope default --json
```

`measure` writes an observation and exits 0 on completed collection, including observations of failing tests. Execution and data errors return 3. It makes no compliance decision. `run` combines measurement and verification for local feedback. Only use a verifier result to gate a change.

The verifier matches the name, content digest, predicate type and any supplied `--scope` and `--challenge` exactly. Scope and challenge live in signed subject annotations and never in the standard. Scope is a producer assertion about which selection was measured. For a run-specific check, issue a fresh unpredictable challenge before collection. Supply that value independently when verifying or in the roster. Reject old challenges in the calling system. Omitting the option on either side when present on the other fails closed.

## Share the definition

A reviewed Git file is sufficient. To distribute one or more clauses as a single artifact, run the following after the local example.

```sh
pin=$("$s" pack standards/tests.yaml --out "$work/team.json")
"$s" install "$work/team.json" --sha256 "$pin" --into "$work/installed"
cmp standards/tests.yaml "$work/installed/tests.yaml"
"$s" run "$work/installed/tests.yaml" examples/rust/lib.rs -- python3 examples/rust_counts.py
```

The bundle contains only sorted filenames and literal YAML under `seikika/clauses/v1`. Duplicate IDs or names are rejected. Distribute the bundle through any artifact store. Pin its digest separately in reviewed configuration. A digest from the same untrusted source gives no publisher authentication. Install requires a new directory. The consumer reviews its own adapter separately.

## Share evidence

```sh
pub=$("$s" keygen "$work/pricing.pk8")
edition=$(python3 -c 'import hashlib,pathlib;print(hashlib.sha256(pathlib.Path("standards/tests.yaml").read_bytes()).hexdigest())')
"$s" run standards/tests.yaml examples/python --name pricing --sign "$work/pricing.pk8" --save "$work/pricing.json" -- python3 -B examples/unittest_counts.py
cat > "$work/team.yaml" <<EOF
pricing:
  path: "$PWD/examples/python"
  receipt: pricing.json
  key: "$pub"
docs:
  exempt:
    owner: documentation-team
    scope: unit-tests
    edition: "$edition"
    reason: Only prose, no unit suite.
EOF
"$s" assess standards/tests.yaml "$work/team.yaml" --json
```

The operator supplies a roster independently of the receipts. Paths resolve relative to it. Instead of `path` use `sha256` with a lowercase expected digest from a trusted artifact inventory. The producer cannot enroll, exclude or exempt itself. A missing file, wrong key, different subject, unsupported contract or incomplete facts leave an unknown result unless an established violation already proves failure. All rows remain visible. A roster with only exemptions is unknown. Exemptions require a named owner, scope, exact edition and reason. A changed clause invalidates an exemption until the operator reviews it. The roster itself must come from an authorized operator. The JSON `basis` field distinguishes a measured outcome from missing facts, mismatched context, rejected evidence and exemptions.

`run`, `verify` and `assess` exit 0 for pass, 1 for fail and 2 for unknown. CLI syntax errors also return 2. Definition and configuration errors return 3. Use `--json` for machine-readable decisions.

For automation, pass both `--edition SHA256` and `--roster-sha256 SHA256`
to `assess`. Get the digests from the approving consumer. The CLI checks the
exact bytes before parsing the clause or following roster paths. A mismatch
aborts the assessment. The convenience command above assumes both local files
are already trusted.

The JSON format `seikika/assessment/v1` records the OpenClauseSpec
`profile`, verifying library and version, clause metadata, aggregate status
and an ordered row per subject. The portal bridge checks the format and
profile before mapping any rows. Use `seikika-verify --version` to identify
the CLI separately.

## What can you trust?

* A trusted local file can be an unsigned, single-subject in-toto Statement v1. `verify --key HEX` and `assess` require a DSSE envelope with one Ed25519 signature, type `application/vnd.in-toto+json` and an independently pinned public key. The signer attests to measurements, never to a policy verdict.
* Only run trusted adapters and tests. They have the caller's privileges. This demo uses local keys and does not isolate secrets from the process. In deployment keep signing separate from untrusted project code. A signature cannot establish completeness of a test suite or honesty of a producer.
* A file digest covers raw bytes. A directory digest covers all regular files except the root `.git` entry, including ignored and generated files. Hash the bytes `seikika-tree-v1` followed by a NUL, then for each slash-separated UTF-8 relative path in byte order append its u64 big-endian byte length, path bytes and raw SHA-256 of its contents. Symlinks and special files are rejected. Empty directories, mode bits, toolchains and external dependencies are outside this identity. Use immutable snapshots for concurrent or untrusted builds.
* Without fresh challenges an old receipt for identical bytes can be replayed. A challenge binds the statement to a request. It does not enforce single use or prove when the underlying measurement was made. There is no clock, key rotation, revocation, live cloud verification or trusted CI service. The example libtest adapter parses human-readable summaries and the Python adapter assumes ordinary unittest cases. Both are prototypes.

## What makes shared evidence usable

The Rust verifier targets the independently selected OpenClauseSpec **0.3.0-draft.1** profile. The parser reads YAML events before any scalar coercion. Saphyr Parser 0.4.1 (MIT or Apache-2.0) exposes aliases, tags and original scalar styles that typed deserialization loses. The CLI continues to read local roster files separately. Do not interpret a draft result as compatibility certification.

Use `--profile FILE` on both measure and verify to bind the SHA-256 of a measurement procedure to a statement. In a trusted assessment roster, supply `profile_sha256` with the corresponding lowercase digest. Keep the actual profile with the receipt. It should identify the pinned collector and tool versions, exact command, relevant environment and configuration digests, inputs, selection and how missing results are handled. Do not put secrets in it. A changed or missing profile on either side yields unknown, even when the signer, source and facts are unchanged. The runner attests to this procedure. A signature cannot prove the runner followed it.

Allow only independently authorized producer keys. Remove a key from the consumer roster to withdraw acceptance. For a live decision the consumer must issue an unpredictable challenge per request, set a deadline and reject expired or consumed requests. A signed receipt remains reusable for historical evaluation. Only the consumer knows whether the request is still open. Treat a missing subject as unknown and compare the roster itself against an independently maintained inventory.

## Replay a decision

A producer can sign two different observations for the same request. For example, a flaky test can pass once and fail on retry. [Both receipts can verify](core/tests/verification.rs) with the same key, source and challenge. Decide which observation controls the release before accepting retries.

* **Historical replay.** Archive the exact clause, authorized roster, source digests, procedure, receipts, verifier version and JSON report. Independently protect the archive digest. Compare the report's `clause.sha256` and each measured row's `receipt_sha256` with the approved files. The latter hashes the complete envelope bytes. A missing or changed input leaves the replay unconfirmed. Keep the original verdict and the replay result separately.
* **Reassessment.** Approve the new clause and roster explicitly. Reuse a receipt only while its evidence contract and requested bindings still match. Record the new decision alongside the old one. An earlier exemption needs review for the new edition.

Within a trusted team, an authenticated inventory of exact observation digests can be enough. A signature lets another consumer check the producer independently of the archive operator. Either way the consumer must choose the evidence for a historical decision.

## A standard for standards

Run `mise run ci` for the ordered suite, including `mise run handbook`. It builds the verifier once. Set `BUILD_DIR` to override the default `../target/verification` output directory. The [replay benchmark](trial/README.md#measure-local-replay-time) runs separately with `mise run benchmark`.

The [local governance test](tests/governance.rs) applies the [pinned behavior clause](standards/behavior.yaml) to every adopted clause, including itself, during `mise run check`. It requires no external checkout.

For the additional interoperability check, run `mise run meta` with PyYAML and the trusted sibling OpenClauseSpec checkout. Set `SPEC_DIR` to use another local checkout. [The trial](tests/meta.py) uses the ordinary CLI and pins the behavior clause's exact SHA-256 on the consumer side. It also checks all internal examples with the independent implementation. [The conformance check](tests/conformance.py) holds the expected example inventory and replays the cases with the Rust verifier.

1. Measure each YAML file against the examples using the independent Python reference. Bind the evidence to the file bytes and include the hashes of the reference implementation and example set in its scope.
2. Verify the signed observations under the behavior clause, including the row whose subject digest equals the policy digest.
3. In a temporary copy, remove the obligation to demonstrate uncertainty and its corresponding cases. The candidate accepts itself. The pinned rule rejects the same candidate evidence. Reusing an old receipt with the new cases yields unknown.

This test exercises the separation between self-consistency and approval. The temporary signing key and local reference code are trusted for the trial. For actual governance keep the approved policy, expected inventory, trusted measuring code and signing authority under independent review. Never execute a proposed package's scripts with a trusted signing key. Review policy changes against the previous edition before updating the consumer pin. The test cannot establish that the expected cases faithfully express human intent.

### Try the Rust comparison engine

Run `mise run meta` here with the sibling OpenClauseSpec checkout. It builds
[the trial comparator](examples/impact.rs) and checks the same generated
pairs and synthetic amendments as the Lean assurance run. Run
`mise run check` for the Rust controls. The installed verifier is unchanged.

The example takes one UTF-8 JSON object per line on stdin with `previous`
and `proposed` editions from the trusted reader. Each must supply `evidence`
and a nonempty `require` object. The caller validates clause identity and
syntax first. Each output line gives the pass-set relation, conflicts and
concrete witnesses, or requests fresh evidence. Discard all output on a
nonzero exit. Tied minimum witnesses may differ between implementations.
