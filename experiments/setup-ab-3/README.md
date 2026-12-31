# Setup A/B, round 3: the same task after `seikika init` reads catalog files

**Question:** how long does a fresh coding agent need to set up a working developer portal over an
existing set of `catalog-info.yaml` files, with a development build of Seikika and with Backstage
1.58.0, when each product's documentation holds a guide for this task?

**Status: frozen 2026-12-25, before the first scored run.** [Results](RESULTS.md).

[Round 1](../setup-ab/RESULTS.md) and [round 2](../setup-ab-2/RESULTS.md) stay as published. In round 2
Seikika lost on tool calls, and its medians were higher for time and tokens. Its agents spent about six
minutes per run waiting for edits to arrive, and all five had to correct the guide's paths and administrator. Both
were changed in the product, so this round runs both arms again. Reading, unpacking, starting and checking took most of the other calls, and nothing removes those. It is about
the box, the operator SDLC and the top-down end.

**What we do with the answer.** The comparison page gives this round's result beside the others, win or
lose, with this scope. A loss or an inconclusive result sends the time that agents lost to the product.

## 1. Same as round 2

The task, the catalog, the six outcomes, the [grader](../setup-ab/harness/grade.py) and its
[controls](../setup-ab/harness/controls.py), the machine image, PostgreSQL, both
[prompts](prompts), byte for byte, the measures, the [analysis](../setup-ab/harness/analyze.py), five runs per
arm, the order S B B S S B B S S B, the [rules for failed and dropped runs, and the 60-minute limit](../setup-ab/README.md#4-the-bar), and the definition of
[work outside the container](../setup-ab-2/README.md#3-the-bar). Earlier files are used from where they are, unedited.

## 2. What differs

| | Round 2 | Round 3 | Why |
|---|---|---|---|
| Seikika | Commit 7c65aa84 | Commit [ede975c7](https://github.com/seikika/seikika/commit/ede975c7b6256055a3966e744b59cc464e0ceb24), built and packed the same way | It holds the [change under test](https://github.com/seikika/seikika/pull/862): `seikika init --from-catalog`, and a connector that notices edited files. It also holds other merged work. Its programs report 0.18.0, which has no release yet |
| Seikika's guide | Starts from a manifest and a policy to copy | Starts from `seikika init`. It also corrects what round 2's agents met: email IDs, `/v1/me`, redaction, the `org.yaml` path and a machine without `createdb` | Part of the change |
| Backstage's guide: updates | `processingInterval` of one minute | [Ten seconds](guides/backstage-catalog-files.md) | Seikika no longer waits. A setting that we chose must not make Backstage wait |
| Backstage's guide: readiness | "Up to a minute" for the first read. Four of five agents slept through it | A command that returns when the app is ready, and the time that removals take | Seikika's `--detach` waits by itself |
| Backstage's guide: optional module | A section of the guide. All five agents took it, though the task does not need it | Left out | Round 2's adjudicator found that it probably overstated Backstage's cost. With it on a page of its own, the practice agent still took it (§6) |

**The changes to Backstage's guide should lower its cost.** We made them because we also wrote that guide, and a
rival held back by our own page would prove nothing.

From Seikika's source we remove what round 2 removed, plus what now holds rounds 1 and 2: their assessments,
the comparison page's section, and the decision that cites their results ([prepare.sh](harness/prepare.sh)).

## 3. The bar

| | Holds if | Fails if |
|---|---|---|
| **T1, time** (primary) | Seikika's median wall time is lower, and the test passes | Backstage's is lower, and the test passes |
| **T2, tokens** | The same, for total tokens | The same |
| **T3, calls** | The same, for tool calls | The same |

Each is tested with an exact two-sided Mann-Whitney test at 0.05 after a Holm correction over the three.
Anything else is inconclusive. If fewer than four runs of an arm pass the grader, all three are
inconclusive, and the first thing the result says is that agents could not reliably set that product up.

**Any claim states all three rounds together.** This is the third test of one question at 0.05, so the chance that
one round is won by luck is above 5%.

**No claim compares the rounds.** Both guides and Seikika changed. The numbers may be set side by side, never tested or
called an improvement.

## 4. Runtime

Every agent is a Claude Code 2.1.358 subagent of type `general-purpose` on the model
`claude-opus-5-6`, started from one session, which has the reasoning effort `medium`. No model or
effort is set for the agent, so it takes the session's.

## 5. Limits, written before the run

The limits of [round 1](../setup-ab/README.md#6-limits-written-before-the-run) and
[round 2](../setup-ab-2/README.md#5-limits-written-before-the-run) apply, except where §2 changes them.
The ones that matter most:

- **This is the third time on one task, and Seikika was changed after each.** The changes serve any directory of catalog files, but
  the same catalog showed the gaps. A win would say that they are closed for a catalog like this one.
- **Faster updates apply only to checkouts on local disk**, such as those that a job syncs or that are mounted into a container. A
  portal that reads GitHub still waits for its interval, and this round does not measure that.
- **We wrote both guides and the product change.** The fit audit has to compare the guides. Both now name details of
  this catalog's layout: `org/org.yaml` and port 8080. So they no longer favor Backstage, as round 2 said of its own.
- Backstage's source holds the original of the graded catalog, as in earlier rounds. Agents have the same entities in `/catalog`.
- Two suggestions from round 2 are not met: usage figures written by the harness, which the runtime does not offer, and a
  catalog that fits neither guide, which would be a different question. The protocol's rule of two repositories is also not met.
- `seikika init` writes files that a Backstage operator copies from a guide. That is the product difference under test, and
  `create-app` is Backstage's counterpart.
- The build is not a release. The mapping package comes from GitHub at `v0.17.0`.
- Wall time includes the waiting that agents choose to do.
- Every agent has this repository's `AGENTS.md` in its context, which favors Seikika.
- The runtime keeps no transcripts, and the usage figures are copied by hand from its report for each agent.
- Five runs per arm find a shift of 2.7 standard deviations four times in five, so modest differences are missed. One catalog, one model, one machine.
- No web interface or browser sign-in is graded.

## 6. Before the freeze

An independent agent [reviewed this design](REVIEW.md). Then both guides are run by script, and one unscored practice run per
arm follows. A practice run may change a guide, the prompt or the harness only to correct something untrue, or something that
stopped or misled the agent. The same reading is applied to both arms, and any change is followed by a new practice run of that arm. Seikika's
commit stays. Nothing changes because of who is ahead.

| Practice run | What it showed | What we changed |
|---|---|---|
| d1, Seikika, 91 s, 86,420 tokens, 10 calls | `init` lists groups but no people when the administrator is missing, so the agent read `org.yaml` | Nothing. The commit stays, and the gap goes to the product |
| d2, Backstage, 372 s, 78,125 tokens, 7 calls | Our guide linked a page on a module that isolates broken files. The agent wrote the module, which the task does not need | The page and its link are gone, so nothing leads an agent to that work |
| d3, Backstage, 220 s, 61,486 tokens, 6 calls | The guide worked as written | Nothing |

All three passed the grader. They suggest that Seikika now needs less time and Backstage fewer tokens and calls. The rows are in
`results/runs.tsv` with `scored` set to `no`. Nothing changes after the freeze.

## 7. Prepare and replay

Lay out round 1's materials first ([its §7](../setup-ab/README.md#7-prepare-and-replay)) in `$ROUND1`
(default `/srv/sb`). Build Seikika's embedded pages with `pnpm build`, and its programs with
`cargo build --release --locked --bins` in a clean checkout of the commit in §2, then:

```bash
python3 harness/render.py --check
harness/prepare.sh ede975c7b6256055a3966e744b59cc464e0ceb24 /path/to/target/release
harness/run.sh up s1 seikika       # then launch one agent with prompts/seikika.md
harness/run.sh finish s1 seikika
python3 ../setup-ab/harness/analyze.py results/runs.tsv
```

The designer's command that finishes a run starts while the host log is still open. That one line, which names `next.sh`, is removed from each host log.

## Reading the completed study

This note was added after the run. The study follows the [DX Benchmarks design](../../docs/design/dx-benchmarks.md).
