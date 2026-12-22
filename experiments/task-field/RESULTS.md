# Task wiring and discovery across 18 repositories

The unchanged reader recovered every confirmed terminal task for **3 of 22 active
cases**. The median agent recovered 22 using shell inspection and 20 with the
inventory available. That gap is sensitive to the labels. This study offers no
evidence of an accuracy gain from giving agents the inventory.

[Registration](README.md) · [Project results](PROJECTS.md) · [Independent review](adjudication.txt) · [Independent recount](recount.txt) · [Replay](REPLAY.md) · [Machine scores](results.json)

## What counted

One case is one practice in one repository. The reader must find the full set of
terminal tasks reached from CI and the full set recommended in agent instructions.
Direct calls count separately. The two callers can legitimately differ.
Twenty-two cases had at least one confirmed route. In the other six,
both sets were empty for the specified tools. For example Vite runs oxlint,
outside the registered vocabulary. All methods matched the six empty cases.

We screened 60 projects and pinned 18 at [a52137e0](https://github.com/seikika/seikika/commit/a52137e0)
after [freezing the design](https://github.com/seikika/seikika/commit/2207118b).
There were 10 JavaScript ecosystem projects (types and lint) and eight Rust
projects (Clippy), with 743 workflow run steps across the sample. Ten projects
had an eligible guide. The sample is disjoint from the previous 30 and cloud pilots.
We inspected source, without executing any of the projects.

Each group has six repositories. The group number counts surfaces that mention
any declared root task. A qualifying CI command and guide mention can refer to
different tasks. Only two Rust repositories qualified for group 2, so the
registered fallback added Vitest. The other groups split evenly by language.

## Exact matches and first leads

Agent cells show minimum, median and maximum exact counts over three fresh
readings per condition. The same projects appear in every reading. The last
column is an exploratory diagnostic, counting a single correct route on either
surface even if the reader missed the rest.

| Surfaces wired to a named task | Active | Static exact | Shell agents | Assisted agents | Static found any correct route |
| --- | ---: | ---: | ---: | ---: | ---: |
| Neither | 9 | 1 | 9 / 9 / 9 | 9 / 9 / 9 | 1 |
| One | 6 | 1 | 5 / 6 / 6 | 5 / 5 / 5 | 2 |
| Both | 7 | 1 | 7 / 7 / 7 | 6 / 6 / 6 | 4 |
| All active | 22 | 3 | 21 / 22 / 22 | 20 / 20 / 20 | 7 |
| Including empty cases | 28 | 9 | 27 / 28 / 28 | 26 / 26 / 26 | 13 |

The static reader got **one complete case per group**. Its three complete
answers were Starship Clippy, Hono types and Svelte lint. It also found
partial routes for TanStack Query, Vite, rust-analyzer and Vitest. Counting
only a first lead changes the picture from 11% to 33% to 57% across groups.
This diagnostic was added after registration. It cannot rescue the primary
hypothesis. The groups are small and differ in language, guide availability,
task runner support and the number of paths to recover.

## Registered decisions

| Hypothesis | Bar | Observation | Decision |
| --- | --- | --- | --- |
| H1, wiring | 20 percentage point improvement from neither to both, four active cases per extreme | 1/9 to 1/7, up 3.2 points | Fails |
| H2, shared tasks | 80% recall, no invented shared names, at least five real names | 2/21, no invented names | Fails |
| H3, assisted gain | At least 10 points, with no extra median false routes | 100% to 90.9%, median false routes rose from 0 to 1 | Fails |

A shared name is a non-direct terminal found on both surfaces for one case.
Solid and Vitest account for 15 of the 21 shared names. More demanding projects
therefore weigh more in route recall. The primary exact score gives each case
one vote. Task names can collide across directories.

| Run | Active exact | All exact | Correct routes | Extra | Missed | Precision | Recall | Shared correct / extra |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Static | 3 | 9 | 9 | 0 | 77 | 100% | 10.5% | 2 / 0 |
| Shell 1 | 22 | 28 | 86 | 0 | 0 | 100% | 100% | 21 / 0 |
| Shell 2 | 21 | 27 | 86 | 1 | 0 | 98.9% | 100% | 21 / 0 |
| Shell 3 | 22 | 28 | 86 | 0 | 0 | 100% | 100% | 21 / 0 |
| Assisted 1 | 20 | 26 | 76 | 1 | 10 | 98.7% | 88.4% | 16 / 0 |
| Assisted 2 | 20 | 26 | 86 | 5 | 0 | 94.5% | 100% | 21 / 4 |
| Assisted 3 | 20 | 26 | 76 | 1 | 10 | 98.7% | 88.4% | 16 / 0 |

The reader found 7 of 55 CI routes and 2 of 31 guide routes. Its nine positive
calls are too few to establish a low false-positive rate elsewhere. Five of
63 type routes, two of ten lint routes and two of 13 Clippy routes were recovered.

## What the disagreements mean

An independent reviewer labeled all pairs without the competitors' outputs.
A second reviewer inspected the source and the union of proposed routes with
arm identities removed. The [blind labels](runs/blind.json) and
[adjudicated labels](runs/reference.json) are byte-identical. No case was dropped.

- **Nushell.** [AGENTS.md lines 16–17](https://github.com/nushell/nushell/blob/da0a525a5c4c/AGENTS.md#L16-L17)
  recommends one alias and describes another. Four agents counted the second.
  Treating the description as advice ties the medians at 21.
- **Solid.** The [build graph](https://github.com/solidjs/solid/blob/4a36957fc4cd/turbo.json#L5-L6)
  can suggest four more CI routes through a package with no build script.
  We require source support and excluded that inference. One agent included it.
- **Vitest.** A [workspace glob](https://github.com/vitest-dev/vitest/blob/ef1e9ec40414/pnpm-workspace.yaml#L30)
  includes declaration fixtures. Their package names match the
  [recursive test filters](https://github.com/vitest-dev/vitest/blob/ef1e9ec40414/package.json#L29-L33).
  Two assisted agents missed five terminals on both surfaces. Omitting the
  fixture paths ties the medians at 21.

[Regrading the alternatives](sensitivity.py) puts the assisted difference
between −9.1 and +9.1 points across the tested variants. Omitting the two
contested pairs gives 20/20 versus 19/20. No variant reaches the 10-point
bar. The observed ranking alone cannot tell us whether assistance hurt.

## What to change next

1. Recover the literal command when only its arguments are variable.
   [Hyperfine](https://github.com/sharkdp/hyperfine/blob/c51615249805/.github/workflows/CICD.yml#L69)
   calls Cargo Clippy directly, but one expression in the flags hides the
   entire line from this reader. Keep a variable executable unresolved.
2. Track the working directory, package filters and task identity together.
   Vite exposes a root type check and delegates a second check to its package.
   Remeda has shared names despite zero root hits. A root-only grouping
   understates organization inside workspaces. Solid's first lexical hit was
   actually npm's built-in publish command. Explicit build and test calls
   kept it in the same group.
3. Add package-owned readers for Cargo aliases, Make patterns and delegated
   workspace tasks. Preserve the evidence chain and mark unsupported edges
   explicitly. Defer interpreting ambiguous prose to review. Retest against
   a fresh sample before recommending assistance.

## Conditions and cost

All six fresh GPT-6 agent runs used the [same prompt](prompt.md) and separate
directory views of the selected trees, backed by read-only hard links. The assisted
directories also contained 451,622 bytes of inventory. The controller launched
shell first, assisted first, then shell first within pairs. Runs overlapped.
Agents reported 24, 22, 22 shell calls for shell-only and 21, 22, 20 for assisted.
Approximate reported minutes were 3, 3, 3 and 2.6, 4, 4 respectively.
All submissions passed structural validation and the source hashes remained
unchanged. Two shell submissions had identical JSON and distinct evidence notes.

The two static passes together took about 5.1 seconds locally, excluding
downloads. An independent re-export matched all tree and inventory hashes.
The auditor verified all selected exports, but could not independently recheck
the 37 eligible trees outside the sample, the five exclusions or historical heads.
These observations do not support a speed or token-efficiency comparison.
We have no per-run token meter or complete enforcement logs. Access and budgets
relied on instructions in a shared environment. No edits, time series, crossover
preference test or Protocol 2 claim. The reader and tool vocabulary stayed frozen.
