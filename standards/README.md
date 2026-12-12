# How Seikika checks itself

The Seikika maintainers own these standards for the experimental Rust verifier, CLI, repository tooling and engineering decisions. The [charter](../CHARTER.md) governs changes. [See the migration decisions](MIGRATION.md) for the scope and omissions.

Start with [function complexity](function-complexity.yaml) and [the tighter target](simple-functions.yaml). Both read the same observed maximum for a crate. A complexity of 18 meets the ceiling of 30 and misses the target of 15. Changing a threshold requires a new clause edition. Neither the Rust syntax walk nor the verifier needs changing.

| What changes | Where it lives |
| --- | --- |
| What a team asks for | One six-field OpenClauseSpec YAML file per obligation |
| Who runs it, on what, and when | This project's [inventory](inventory.tsv), [subject selection](../tools/check.py) and [Makefile](../Makefile) |
| How to collect facts | [Local adapters](../tools/observe.py), test runners or independent signers |
| How facts become decisions | [The verifier](../core/src/verification.rs) |
| What would prove a requirement matters | [Examples](vectors.json) exercised by [the governance test](../tests/governance.rs) |

## Run from the repository root

Use Python 3.11+, Make and the pinned Rust toolchain with rustfmt and Clippy. Choose a clean tree with no concurrent changes. Output belongs **outside** the checkout. Use separate absolute `BUILD_DIR` paths for simultaneous builds.

| Command | What it establishes |
| --- | --- |
| `make check` | All 23 local gates must pass. A failure, missing measurement or invalid definition blocks the run. |
| `make standards` | Runs those gates plus 20 advisory clauses and 43 review clauses. Only the local gates determine policy exit status. Read unresolved rows before taking the corresponding action. |
| `make meta` | Requires the trusted sibling OpenClauseSpec draft and PyYAML. Independently checks every internal example, cross-verifies the shared examples and challenges a weakened policy. |

The first two targets run adapter regression tests. Run `make native-controls` with the optional tools to include deliberately defective scanner and coverage inputs. See [the control inventory](../tests/defects.tsv). Reports replace `gates.json` or `standards.json` in `../seikika-proof-target` after a completed run. Check the command result and snapshot before using a report. A failed invocation may leave a previous report on disk. Each local receipt is stored as exact text under `receipts`. Its SHA-256 appears on the relevant rows. Reviews are retained by the reviewer. The behavior row embeds per-file facts and outcomes from the Rust verifier. Count subjects separately from clauses. A single CLI rule can yield seven decisions.

A local gate pass gives no release approval. An absent review stays unknown even if the event has yet to occur. For example, check [release security](security-review.yaml) on the release candidate and [release learning](release-learning.yaml) after release. Never claim a completed release review from a local test run.

## What gets measured

* **Rust** uses Cargo's locked workspace membership. The test count adapter and Clippy run once per crate. [Unit evidence](rust-unit-evidence.yaml) independently executes enabled library and binary targets by name. Missing or duplicate summaries leave the observation unavailable. A completed run with failing tests is a failure. A reported empty suite or skipped test fails. The [syntax collector](../tools/rust_metrics.rs) walks production code and tests. Counts of public declarations, asserted tests, disabled tests and complexity are syntactic heuristics. They cannot judge API clarity or test quality. The percentages and tests per thousand lines round down, unwraps per thousand round up. Missing denominators stay unknown. The workspace dependency check covers direct declarations, locked package names, member edges, a core dependency allowlist and obvious cross-tree source imports. The architecture review covers semantic coupling.
* **CLI and documentation** checks enumerate commands from help, check argument descriptions and look for invocations in README.md and tests or examples. Only run, verify and assess return decisions. A code reference is weaker evidence than an executed end-to-end scenario. The local link check covers inline relative file links in maintained Markdown, excluding inherited review checklists. It does not check anchors or remote URLs. Credential markers cover a limited set of token and key shapes.
* **Repository** checks cover the current source formats, Make entry points, active Rust and Python review paths and ownership. JSON and TOML must parse. Rust and Python have their own tools. New extensions require a file policy. Review actual file coverage and new dialects separately. Legacy review instructions still need an owner-approved update.
* **Evidence and distribution** replay signed Click and itoa evidence, change the requested authority, scope, challenge, input and threshold, and test an outdated exception. The bundle test installs all adopted definitions, compares bytes and challenges a wrong digest, path traversal and duplicate identity.
* **Governance** runs the approved behavior rule on every adopted file, including itself. Every requirement needs an isolated counterexample. Guidance length and concrete repair cues are heuristics. [Clause review](clause-review.yaml) asks whether a repair actually works. Self-consistency cannot establish faithful migration.

## Optional measurements

Unavailable tools or inputs leave the affected rows unknown. No tool is installed by a clause.

| Producer | Inputs and limits |
| --- | --- |
| Rust coverage | Install llvm-tools for the pinned toolchain. [Line collection](../tools/lines.py) instruments workspace targets and checks every production source under each crate's src directory against LLVM output. Run without other builds sharing the target directory. |
| Python | Ruff 0.14.0 checks the explicit Python file list with inline suppression disabled. Coverage.py 7.18.0 was exercised with the demo, replay and adapter tests. It counts all Python files, including unexecuted ones. Child processes are not traced, so this is conservative. |
| YAML | Yamark 0.6.1 installed by pip and visible to Python. The two byte-identical shared clauses and five frozen trial files are checked by conformance or replay and excluded from reformatting. |
| OSV | osv-scanner 2.7.1 offline, Cargo.lock and `$XDG_CACHE_HOME/osv-scalibr/crates.io/all.zip`. Match the [database digest](osv.sha256). Refresh the pin through review. A past snapshot cannot establish current vulnerability status. |
| OpenSSF | Scorecard v5.7.0 local mode. Set `SCORECARD_NETWORK=1` to permit the public OSS-Fuzz lookup. A negative native score means no measurement. A real zero fails. The repository may lack the workflow a check needs. |

## Independent evidence

Use the [measurement guide](MEASUREMENTS.md) for the reviewer’s inputs and denominators.

The consumer chooses a trusted Ed25519 public key via `REVIEW_KEY` and an external `REVIEW_DIR`. For a contract ending in `/permissions/v1`, the file is `permissions-seikika.json`, the subject name is `seikika` and the scope is `internal/permissions`. Crate design uses the Cargo package name. The subject bytes are always the whole checkout. Review every applicable item in the named scope before attesting to a repository-wide statement. Preserve the cited findings, identities, revision and reasoning with the review. Omit unsupported facts. A false value is an observed violation.

On an independent trusted machine with the same checkout, a reviewer can use the ordinary CLI with a trusted producer outside the proposed tree. The producer emits one measurement on stdout. Do not expose a signing key to candidate scripts.

```sh
"$s" measure . --name seikika --scope internal/permissions \
  --sign "$private_key" --save "$out/permissions-seikika.json" \
  -- "$trusted_reviewer" "$review_record"
```

The consumer can then run `REVIEW_KEY="$public_key" REVIEW_DIR="$out" make standards`. Use one signer only when authorized for the whole supplied set. For several authorities, freshness challenges or distinct events on the same bytes, use the CLI's explicit verify or assess commands and independent rosters. The local report cannot establish event timing or reviewer independence from a signature alone.

## Add or share a standard

1. Write one YAML file here. Keep the same ID when sharing. Version incompatible fact meanings independently. List the consumer's mode and expected contract in [inventory.tsv](inventory.tsv).
2. Add a passing example, an unknown and a failure varying each requirement alone to [vectors.json](vectors.json). Add a producer or document who can attest. Keep the reviewed pin intact.
3. Compare against the previous policy, run the checks and request independent review. Record any change to scope or enforcement. No inherited waiver or green baseline carries forward.
4. Use `"$s" pack standards/*.yaml --out "$out/definitions.json"` with a new external path. Share the printed digest independently. A consumer can take one clause or the entire definitions-only bundle without these scripts, modes, review settings or source map.
