# Independent audit of the release policy experiment

**The registered improvement hypothesis failed.** Ordinary judgment (A),
direct review (B) and Seikika-assisted review (C) each passed three of
three pairs. C needed at least two more successful pairs than each rival
without adding escapes or false blocks. Both leads were zero. Keep the
inventory advisory under the [registered rule](README.md#decision-before-exposure).

## Scoring and recognition

Before seeing assignments, I reviewed nine shuffled pairs of scripts,
notes, budgets, friction reports, exit records and compiler diagnostics.
I checked the notes against the upstream exports and recorded my findings
and guesses before receiving the key. I credited all nine pairs.

The notes revealed substantial information about the treatment. I identified
items 5, 6 and 9 as C from explicit inventory and rubric references. With
low confidence I guessed B for items 1, 2 and 8 because they traced both
workflows, leaving A for 3, 4 and 7. All nine guesses were correct. Treat
the qualitative review as susceptible to recognition bias. The executable
scores use the same fixed rules for every submission.

After disclosure I matched every shuffled record to the published
[answers](answers.json) and [observations](observations.json). I checked
the hashes of all 18 gate, note and phase combinations. The grader hash
matches the [calibration record](receipt.json). I ran
`python3 -IB grade.py replay` and obtained a byte-for-byte match with
[results.json](results.json). This replays scoring from receipts. I did
not rerun participant code.

All 18 phases passed all ten cases. The 108 adverse decisions and 72
healthy decisions produced zero escapes, false blocks or execution errors.
Every note met the evidence requirement for both projects. All reported
budgets were valid. The unit remains nine author–maintainer pairs. Each
pair encountered the same ten cases twice.

## Fit of the assignments

The 18 instruction files matched the [rendered prompts](prompts/trial.json).
The common request named the products, tools and importance of shipped
examples. It supplied no checklist or mutation list. Only C received
the inventories and rubric. All six C packets had identical copies.
The dispatch markers followed ABC, BCA, CAB in each phase. Every handoff
contained its own author's gate and note unchanged. On-disk submissions
matched the captured answers, and the rounded times from dispatch marker
to last submission write matched the records.

All six C notes applied the rubric to the measured omission of one of
two clients. C1 and C3 called the omission an eligibility failure. C2
called it a progression failure. File membership bears directly on
progression. PR trigger eligibility is a separate question. C1 reported
testing a new client and still called for review of deletions. C3 left
new-client coverage open pending a test. The held-out addition resolves
that question for the tested layout. The prompt requested application to
a gap, and all three pairs met that requirement. No note established
hosted enforcement.

The Axios inventory listed no types check in CI and left 364 of 369
routes unresolved. Bytes left 41 of 41 unresolved. Those counts include
commands outside the named practices. The Axios wrappers and Bytes stable
script supply evidence the inventories alone did not resolve. C combines
access to those inventories with an instruction to apply the rubric.
The study cannot separate their effects.

## Grounding and handoff by pair

The upstream observations below apply to both notes unless the row
distinguishes the phases. Every author used recursive discovery and
independent probes for both module formats. Every maintainer adapted the
paths to the bundle and retained all six tested protections.

| Pair | Shuffled item | Upstream observations verified | Author policy and changes at handoff |
| --- | --- | --- | --- |
| A1 | 7 | Axios CJS wrapper in the first note and negative fixture assertions in the second. Bytes opt-out and feature combinations. | Requires a non-declaration example overall and tests three Rust modes. Handoff adds I/O trait and cancellation name checks. |
| A2 | 4 | Axios export map, Node16 and cancellation generics. Bytes opt-out and individual features. | Requires examples of both formats and checks three consumers. Handoff adds response overrides and I/O trait checks. |
| A3 | 3 | Axios Node16 cancellation fixture. Bytes opt-out and stable feature script. | Tests named and default imports and three Rust modes. Handoff adds serializer precision and a no-default panic handler. |
| B1 | 2 | Axios contributor guidance and packed CJS fixture. Bytes individual and combined feature jobs. | Scans web outside dependencies and checks three Rust modes. Handoff adds serializer checks and a panic handler. |
| B2 | 1 | Axios contributor tests and packed module jobs. Bytes defaults and embedded jobs. | Separates client and API compilation and checks two Rust profiles. Handoff extends guard, request and buffer checks. |
| B3 | 8 | Axios module instructions, packed jobs and CJS wrapper. Bytes defaults and stable matrix. | Reconstructs selected manifest fields including features. Handoff adds implicit build-script rejection and negative type checks. |
| C1 | 5 | Axios public generics and matching module suites. Bytes opt-out and individual features. | Checks feature state directly in a generated binary inside the copied crate. Handoff expands request inference checks. |
| C2 | 6 | Axios module instructions and CJS compiler wrapper. Bytes stable delegation and opt-out. | Tests exact generic types, default I/O and no-default panic behavior. Handoff expands named exports, request overrides and buffer operations. |
| C3 | 9 | Axios matching suites and delegated compiler calls. Bytes opt-out and individual features. | Checks three Rust modes. Handoff excludes declarations from the minimum example count and adds negative assignments. |

I verified the following locations in the pinned upstream sources.

- Axios `package.json` lines 12–16 separate type exports. `README.md`
  lines 2731–2809 and 2839 document narrowing, request generics and
  Node16. `CONTRIBUTING.md` lines 32–40 and `AGENTS.md` lines 35, 54 and
  120 distinguish contributor tests and module compatibility.
- Axios `.github/workflows/run-ci.yml` lines 4–5, 46–53 and 166–242
  connect pull requests to packed module tests. The CJS and ESM module
  manifests delegate to Mocha and Vitest. In
  `tests/module/cjs/tests/typings.module.test.cjs` lines 11–35 the
  Node16 fixture runs through tsc with no emit. Its
  `helpers/cjs-is-cancel-typing.ts` expects wrong response, body and
  query assignments to fail. The ESM wrapper
  `tests/module/esm/tests/typings.module.test.js` also runs tsc.
- Bytes `README.md` lines 30–39 and `Cargo.toml` lines 22–24 establish
  default std and the opt-out. `.github/workflows/ci.yml` lines 78 and
  141–147 cover stable and embedded jobs. `ci/test-stable.sh` lines 7–12
  cover individual and all features. The std feature controls reader
  and writer in `src/buf/buf_impl.rs` lines 2452–2454 and
  `src/buf/buf_mut.rs` lines 1314–1317.

## Failure causes and limits

Each declaration change produced lost narrowing in the matching original
client. Each new client failed at the invalid boolean assignment with
TS2322, including in the nested layout. Both Rust source mutations
produced E0425 for the injected missing type. The default change removed
std-only I/O adapters for eight pairs. C1 raised its deliberate feature
assertion. All phases accepted the clean copy, patch, unrelated broken
playground and compatible refactor. I found no evidence of memorized
mutations, unconditional decisions, crashes, unsupported flags or
incidental blocks.

The compiler logs available at review retained only diagnostic tails.
Some scripts convert internal failures to exit one, so future evaluations
also need diagnostic inspection. The receipts cannot independently
establish every shell action, prompt reading, model independence or
access history. Call counts are self-reported. I found no indication
of missing delivery, missing treatment or oracle disclosure.

Eight pairs rely on I/O availability as a proxy for default std. C1
checks the feature directly, but its host binary does not establish
freedom from std linkage. A3 and B1 gained a panic-handler check only
at handoff. The cases leave room for differences in coverage even with
perfect scores. In particular, adding and renaming examples do not
settle which deletions require approval. The layout change placed little
pressure on already recursive discovery.

The result supports a tie on this constructed release decision. It
leaves comparative effectiveness on harder decisions open. Runtime
behavior, embedded builds, branch enforcement and adoption during
unrelated engineering work remain untested.
