# OpenClauseSpec · 0.3.0-draft.1

This public working draft defines one clause and how to decide whether a supplied observation satisfies it. [FORMAT.md](FORMAT.md) is normative. Select the profile out of band and check the [compatibility notes](FORMAT.md#compatibility-and-versioning) before changing profiles.

Our [foundational charter](CHARTER.md) requires us to check our own clauses, including the rule that governs them. From this directory, review and trust [mise.toml](mise.toml), then run `mise run check` with Python and PyYAML.

From the Seikika root, run `mise run openclausespec:check`, `mise run openclausespec:proof` or `mise run openclausespec:independent`. Inside this directory or a standalone checkout, omit the `openclausespec:` prefix.

A clause is one reviewable requirement with a stable ID and a decision anyone can reproduce from the same facts. Start with a single UTF-8 YAML file in the repository that needs it.

```yaml
id: urn:uuid:bd46b5d2-56ac-44e5-a82f-c3c5ea3fb001
must: The selected unit suite must pass at least one test and have no failures or skips.
why: A green exit can hide an empty or disabled suite.
fix: Restore test discovery, enable skipped tests and fix failing cases.
evidence: https://example.org/evidence/test-counts/v1
require:
  passed: {min: 1}
  failed: 0
  skipped: 0
```

The team that owns the suite chooses how to run it. A team adopting the clause can keep its own runner. Both agree on what the counts mean. A receipt containing one pass and no failures or skips satisfies this clause. A zero exit code by itself leaves the result unknown.

Read the [format and example measurement contracts](FORMAT.md) and compare [unit tests](examples/tests.yaml) with a [restore drill](examples/backups.yaml). The project that maintains a clause owns its wording. Each adopter decides scope, exemptions, source of evidence and enforcement.

## Two questions about one run

The same observation can answer [did any selected test fail unexpectedly?](examples/suite.yaml) and [did we deselect any collected cases?](examples/selection.yaml). A report that omits deselections can settle the first question and leave the second unknown. Changing a threshold changes the clause edition. Changing how a skip is counted changes the measurement contract.

## Review a change before adoption

From the repository root, run these standalone checks with Python and PyYAML.

```sh
python3 -B openclausespec/impact.py analyze verification/standards/*.yaml --format text
python3 -B openclausespec/impact.py diff verification/trial/evidence/policy/{suite,twelve}.yaml
```

For `analyze`, choose clauses that apply together to one subject and one observation per evidence contract. Supply one edition per ID. Both commands default to JSON. Add `--format text` for a review summary. The scan groups clauses by contract before comparing pairs. The JSON lists pairs that cannot both pass, pairs with identical pass conditions and pairs where passing one guarantees the other. The `implied` clause may still be useful as a reporting target. Exit 1 means a contradiction. Exit 0 includes advisory findings and exit 2 indicates an input error.

A `collective` finding lists clauses that together imply another clause when no single clause does. For example, requiring at least three replicas and at most three replicas implies exactly three. The reported sources suffice and may include extra clauses. Review one removal at a time and rescan. Removing every implied clause at once can lose requirements.

The scan assumes all inputs apply together. Run separate scans for distinct scopes such as development and production. An inconsistent group appears under `skipped_collective` because no observation can satisfy it. The scan still reports its pairwise findings.

For `diff`, supply two editions of the same ID. Raising the minimum from one to twelve gives `stronger`. Eleven passes and zero failures is a `previous_only` example. A `proposed_only` example demonstrates the reverse. Both examples mean the change is `incomparable`. A missing fact can give `unknown` on the other side. A changed evidence contract requires fresh evidence and skips replay.

For the same contract, `counterexamples` gives one synthetic fact object with the fewest keys for each possible change among `pass`, `fail` and `unknown`. Each row names the `previous` and `proposed` decisions. For example, one pass with the failure count missing changes from `unknown` to `fail` when the minimum rises to twelve. A known violation takes precedence over missing facts. A changed contract has no counterexamples.

The scan shows the same examples for contradictions and strict pairwise implications, labeled `left` and `right`. A type mismatch can make the other clause unknown even when no common pass exists. The interval comparison establishes the conflict. The examples illustrate its effect.

For each key the analyzer tries omission, both booleans and one integer from each region separated by the two tests. It keeps the shortest example for each of at most nine decision pairs. Later keys can only combine with those decisions, so discarding longer examples preserves every reachable change.

The comparison treats each fact as independently optional and uses exact boolean values and inclusive unsigned integer ranges. Counterexamples describe possible fact objects under the draft. Review whether a producer can actually emit them. The comparison cannot establish prose equivalence, producer invariants, real applicability or the value of a requirement.

### Check the interval model

With [Lean 4.19.0](https://github.com/leanprover/lean4/releases/tag/v4.19.0) on PATH, run `mise run openclausespec:proof`. CI checks changes to this directory with the same command. [Intervals.lean](Intervals.lean) proves when typed intervals are disjoint, when one contains another and how two bounds imply a target for a present fact. Ordinary scans use Python alone.

The formal model assumes valid intervals. It leaves parsing, missing facts and selection of supporting clauses to implementation tests. `mise run openclausespec:check` compares all 20,449 ordered pairs of a finite set of two-fact requirements with the reference evaluator.

### Replay historical evidence

Add `--roster PATH` to `diff` with an operator-approved [assessment roster](../verification/README.md) and signed receipts. Use trusted historical subject digests, keys, scopes and challenges. Set `--verifier PATH` if `seikika-verify` is outside PATH. Run `mise run verification:replay` to exercise the signed Click and itoa trial.

The tool calls `assess` twice, pins the input bytes for consistency and rejects changed subjects or receipt digests. These pins cannot establish operator approval. Inspect `replay.transitions` and each subject’s decision and basis, including missing evidence and expired exemptions. A successful diff exits 0 even when subjects regress. Keep the adoption decision separate from this report.

## Handoff between tools

* **Authors** should quote ambiguous keys such as `"on"`, `"no"` and `"2026-01-12"` when a clause will also pass through older YAML software. A YAML 1.1 reader can interpret these as booleans or dates. Decide the spelling before pinning the edition. Reformatting a published rule changes its digest.
* **Producers** report facts under a versioned contract. A count of skips cannot identify which tests were skipped. If an adopter needs that distinction, keep the prior observation and choose a new measurement contract for the new question.
* **Consumers** should preserve original bytes through authentication and validation. Even an extra JSON field containing `-0` invalidates the facts. Parsing with a default JSON decoder and then serializing again can silently change it to `0` or erase duplicate keys. For a surrounding JSON statement, use a strict token-preserving decoder at the first read. The Python reference supplies `read_json(raw)` for JSON using the draft’s numeric and key restrictions. The caller still validates the statement shape and bindings. Use `evaluate` directly for standalone fact bytes.

The draft follows [YAML 1.2.2 section 5.4](https://yaml.org/spec/1.2.2/#54-line-break-characters). U+0085, U+2028 and U+2029 are literal content. Use spaces for alignment. A tab may separate a key and value but cannot indent a mapping. The Python adapter relies on the PyYAML 6.x reader for scalar boundaries. Test upgrades against the shared conformance cases, including literal keys containing question marks and tabs.

## Can a clause check itself?

[Our behavior clause](examples/behavior.yaml) requires a passing example, an unknown example, one isolated failure per requirement and zero disagreements. Its own six examples exercise those same four requirements. The reference implementation first runs those finite examples and counts outcomes. It then compares those counts with the rule once. There is no recursive call to evaluate the evaluator.

Run `python3 reference.py` to check all examples or `python3 reference.py examples/behavior.yaml` to emit just the [measurement](FORMAT.md#checking-a-clause-with-a-clause) for this clause. This is a consistency check. A consumer should review changes against its last accepted edition, especially if the rule and examples change together.

## Try the decision rules

```sh
python3 -m pip install -r requirements.txt
mise run check
```

[The reference evaluator](reference.py) checks the [governed examples](vectors.json) and [validation and decision cases](conformance.json). The latter preserve YAML and JSON as raw text so independent implementations can detect duplicate keys and exact numeric spellings. See the [corpus interface](FORMAT.md#conformance-cases). `mise run check` also exercises malformed bytes and the measurement of isolated failures.

From this directory, try the same observation against two clauses.

```python
from pathlib import Path
from reference import evaluate

facts = b'{"passed":3,"failed":0}'
for name in ("suite", "selection"):
    raw = Path(f"examples/{name}.yaml").read_bytes()
    print(name, evaluate(raw, facts, subject_matches=True,
                         evidence="https://example.org/evidence/test-counts/v2"))
# suite pass
# selection unknown
```

`evaluate` takes clause and facts bytes, or `None` for absent facts. Its defaults assume matching subject and evidence for fixtures. `load_clause` validates clause bytes and raises `ValueError` on invalid input. `decide` expects validated mappings and a usable observation. The reference uses PyYAML for syntax with explicit Core scalar resolution. Its coverage is limited to the tested cases. It does not authenticate evidence, establish subject bindings, run external commands or guarantee safe resource use on hostile inputs.

This experimental revision replaces the earlier package and engine design. No runtime, registry, signing system, organization hierarchy or command syntax is required to exchange these files.

## Independent implementation

A separate implementer received only FORMAT.md and a YAML library. Before seeing the shared corpus, the [JavaScript implementation](independent/README.md) produced all 109 expected outcomes on its first blind run. It has its own parser, exact integer handling and tests. The comparison driver withholds expected outcomes from the implementation.

With Node.js 20 or newer, run `npm ci --prefix independent --ignore-scripts` and `mise run independent` to compare the two implementations on the raw corpus, the five example clauses and 54 generated boundary cases. These finite tests do not certify arbitrary YAML parsers, the truth of observations or a production trust policy.

### Decision proofs

[Decisions.lean](Decisions.lean) models a distinct fact key as a layer of
choices. Each choice supplies two decisions and a presence bit. The integer
cut lemma shows why region starts suffice. Boolean values and omission are
enumerated directly. For any such layers, pruning preserves reachable pairs
and returns the minimum number of present facts for each. Equal-cost ties
denote the same state. The proof compares mathematical paths, without proving
the parser, the Python implementation or the choice of a particular tied example.

[Rollup.lean](Rollup.lean) models the Seikika consumer's roster policy.
A valid exemption removes a row from consideration only for its exact edition.
Combine unfinalized summaries before turning a wholly exempt roster into
unknown. The CLI separately rejects an empty roster and checks exemption
metadata. These are consumer rules outside the single-clause format.

### Compare another implementation

From this directory run `python3 -B compare.py --minimize --engine node independent/cli.mjs`.
Replace the command after `--engine` with any trusted executable and its arguments.
The harness appends a temporary JSON file path and the VERSION string. Read the
array in [conformance.json](conformance.json) format without `expected`. Keep raw
clause and fact strings intact. Reject unsupported versions and return a JSON
array of status strings in order on stdout, with diagnostics on stderr.

The built-in comparison also requires the decision basis. To use this mode
with an external reader, run `python3 -B compare.py --structured --engine node independent/cli.mjs --structured`.
Each answer must then be an object containing only `status` and `basis`.
The reader exits zero for a successful batch, even when individual clauses fail.
Use `python3 -B compare.py --export` to inspect all public inputs and expectations.

Use `--corpus FILE` before `--engine` to replay a saved array with expectations.
Exit zero requires every case to agree with both Python and the expected decision.
The report includes a digest of the parsed corpus. It may include raw evidence,
so use sanitized cases. For valid facts, minimization tries deleting each key
once while preserving both decisions. Batch-dependent errors may require
replaying the original corpus. This protocol covers clause decisions only.

### Replay Lean decisions

Run `mise run proof` here to check the committed table. After reviewing a
model change, regenerate it with `python3 -B proof.py --write`. The table
crosses eight values (including omission) for each of two facts. The proof
covers the decision fold. The generated examples test its connection to YAML
and JSON consumers. Run `mise run independent` after installing the reader.
Seikika's root `test:portable` also replays the internal inventory with all
three readers. This reuses saved inputs without calling a measurement producer.

### Compare baselines

`Ratchet.lean` proves the known-count and finding-identity rules separately.
The count proof assumes exact integer comparisons. The CLI compares numeric
evidence as doubles. An unknown between two counts breaks the monotonicity
argument. A compact baseline also blocks new unknowns. From the checkout root
run `lean --run openclausespec/Ratchet.lean | diff -u crates/seikika-cli/tests/ratchet.json -`
and `cargo test -p seikika-cli --bin seikika lean_ratchet` to check both sides
of the count table. The model excludes local holds and policy changes.

### Reuse evidence

`Policy.lean` models the context checks after trust and schema validation.
A receipt can expose facts for only one subject, digest, scope, profile,
challenge and evidence contract. Within that context, interval containment
characterizes which threshold changes preserve every passing observation
in the abstract domain. A real producer may emit fewer values. Signature
validation, receipt decoding and missing facts require separate checks.
Run `mise run verification:replay` from the repository root to exercise
signed examples and verify rejected receipts keep their facts private.

### Review histories

`History.lean` models a single submitted rollback attempt. Both named
reviewers must grant it and the selected release must still match at
dispatch. Success requires both observed facts to match a condition that
did not already hold. A restart cannot turn an unknown effect into success.
A restart while the command works makes its effect unknown. Once the command
has returned, a restart leaves the attempt waiting for an observation.
Retries leave the modeled state unchanged. The model assumes durable grants
and makes no claim about storage, actual deployment or concurrent execution.

For peers, the proofs concern a single reader's roster. Mutual paths reverse
within that view. Dropped entries reject old heartbeats even across repeated
replays. Different readers can still disagree during a partition.

From the root with the `wasm32-unknown-unknown` target installed, run
`node npm/site/scripts/action-playground.mjs`
and `cargo test --locked -p seikika-org --lib peers::`. The verification
portal checks the theorem names cited for every operation in the contract
inventory. Review the statements when changing the implementations.

### Check semantic comparisons with Lean

Run `python3 -B proof.py` here with Lean 4.19.0. The proof check runs a
batch through [OracleMain.lean](OracleMain.lean). For each pair of validated
editions with matching evidence, the oracle returns the pass-set relation,
conflicting keys and the minimum fact count for each reachable decision
change. A different evidence contract requires recollection.

[Oracle.lean](Oracle.lean) proves coverage of omitted, boolean and unsigned
values, both directions of pass-set difference and the conflict test. It
also proves that collapsing tied paths preserves the mathematical minima
in [Decisions.lean](Decisions.lean). The proofs assume one layer per key.
They exclude parsing, grouping, relation labels and serialization.

The same command runs [differential.py](differential.py) on boundary pairs,
fixed regressions and seeded multi-key comparisons. Each concrete witness
must reproduce both decisions under the reference evaluator. A mismatch
prints a smaller replay pair where possible. Copy both `require` objects
into `REGRESSIONS` when fixing a failure. The consumer also passes
`--standards` to check synthetic edits to every adopted clause. Rewording, changes of
evidence, adding and removing a requirement, and incompatible types cover
all five relations. Each inclusive bound also moves one step in each valid
direction. Swapping keys tests overlapping pass sets. Changing two types at
once tests multiple conflicts when the clause has at least two keys. The
reference evaluator checks the exact conflict list even when the readers
agree. The log reports counts separately from real policy amendments.
