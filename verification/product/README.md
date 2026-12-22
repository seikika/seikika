# Product standards

Start with a decision someone has to make. The maintainer group owns this adoption. Design owns the keyboard journey, visible result and recovery. The developer tools product owner owns the [meaning of CLI messages](writing/README.md). Reviewers decide which behaviors warrant protection, why an example is representative and what a counterexample would look like. The UI and CLI teams then keep those examples reproducible. The operator chooses whether to enforce them.

| Decision | Evidence supplied | What remains open |
| --- | --- | --- |
| Can I trust this [catalog result](design/README.md)? | A filtered report, keyboard actions, matching identities, focus and visible level qualifications at two widths | Interpretation, full visual quality, spoken feedback and other locales |
| What happens if I confirm? | A real preview and refusal, action schema, exact target, recovery advice and limits of the completion check | Whether the developer understood it or the intended change took effect |
| Has everyone accepted this example? | [Signed notes](review/README.md) from distinct assigned roles on one artifact and request | Whether people are independent, the evidence is representative or someone may authorize a release |

The [UX design workflow](design/README.md) brings the rendered interactions and the fourteen independent design ratings together. The panel clause lives in the handbook. A passing browser run leaves the review open until the panel evidence exists.

The existing independent [behavior policy](../standards/behavior.yaml) governs these examples. The nine clauses live here with their producers and inventory in [check.py](check.py). The foundation inventory remains a separate adoption. The consumer checks all names, bundles the definitions without code, installs them, compares exact bytes and replays the examples with the Python and JavaScript readers. Each obligation needs a pass, an unknown and a failure that isolates each requirement. The Rust CLI verifies live measurements. The restore and focus rules share the same search receipt. Signed review tests exercise objections and missing reviewers separately.

## Run the consumer

Use the repository toolchain, workspace dependencies and Python with PyYAML. From the root, build the embedded UI and CLI, install the independent reader dependencies, build the verifier and install Chromium. CI has already built these inputs when it runs the product task.

```sh
pnpm install --frozen-lockfile
mise run build
mise run test:openclausespec
mise -C verification run build
pnpm --filter @seikika/astro-report exec playwright install chromium
mise run test:product
```

For a system Chromium set PLAYWRIGHT_CHROMIUM_EXECUTABLE. For a focused run after building, put target/debug and target/verification/debug on PATH and set SEIKIKA_CONNECTORS_DIR to the absolute target/debug path. Run `python3 -B verification/product/check.py --area writing` or select design or review. All runs check the clause inventory. Pass `--out /tmp/new-product-run` for a fresh evidence folder. Keep these files private until inspected. They contain full renderings. The capture removes confirmation tokens. CI discards the files. An unavailable collector stops the task. Only a verified pass counts as a pass.

### Inspect or replay a retained run

The full run writes `library/index.html` and `library/policy.html` in the output folder. In the handbook, look for **Verification history**. The eight measured product decisions and the handbook reading decision point to the exact captured subjects. The reading check covers the standalone `handbook.html` that existed before the observations were attached. This avoids a circular claim about the evidence page itself. The review scenarios use disposable identities and leave actual agreement undecided.

Keep `history.json` beside the subjects and receipts. To replay a trusted local run against the current checkout without launching a browser or collecting fresh evidence, use a new output path.

```sh
python3 -B verification/guide build --history /tmp/new-product-run/history.json --out /tmp/replayed.html
```

A changed contract, clause or measured subject invalidates the old result. Preserve the originals and run the affected checks again. A verified observation applies to that example, renderer and scope. It cannot establish that every page meets every product expectation.

## Change an obligation

1. Identify the decision owner, affected work, consequence and evidence that would change the decision. Prefer an existing observation. Establish who can reject the example before inspecting results.
2. Record the reviewer rationale and unresolved objections against the exact proposed artifact. Retain previous editions. Require a fresh review when the language, selection, renderer, effect or protected interaction changes. The signed workflow is operator-run. The automated task tests the mechanism with disposable identities and enforces eight measured behaviors. CI itself gives no editorial approval.
3. Put the clause, examples, controls and producer contract together. Give a changed evidence meaning a new ID. Test valid variation and a plausible shortcut. Explain deliberate local constraints such as the approved English templates. The rule can travel alone. Supply the guide and an independently trusted producer when someone needs to reproduce a result.
4. Rebuild, run the scoped checks, then run the whole product task. Keep the previous inventory and review removals. A smaller passing roster can hide lost coverage. This [handoff study](../../experiments/product-handoff/RESULTS.md) found no accuracy advantage over good prose or direct checks on small migrations.
