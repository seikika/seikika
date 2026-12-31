# Setup A/B, round 4: the same task after `seikika install` fetches the programs a portal needs

**Question:** how long does a fresh coding agent need to set up a working developer portal over an
existing set of `catalog-info.yaml` files, with a development build of Seikika and with Backstage
1.58.0, when each product's documentation holds a guide for this task?

**Status: frozen 2026-12-25, before the first scored run.** [Results](RESULTS.md).

[Round 1](../setup-ab/RESULTS.md), [round 2](../setup-ab-2/RESULTS.md) and [round 3](../setup-ab-3/RESULTS.md) stay as
published. Seikika has won none of their nine tests. In round 3 it lost on tokens and tool calls. Its agents unpacked four
archives and set up OpenFGA, ran `seikika init` twice to see its choices, looked for a person to give the token to, and four of five read
other pages about running a portal. Those were changed in the product and its guide, so this round runs both arms again. It is about the
box, the operator SDLC and the top-down end.

**What we do with the answer.** The comparison page gives this round's result beside the others, win or
lose, with this scope. A loss or an inconclusive result sends the time that agents lost to the product.

## 1. Same as round 3

The task, the catalog, the six outcomes, the [grader](../setup-ab/harness/grade.py) and its
[controls](../setup-ab/harness/controls.py), the machine image, PostgreSQL, Backstage's [prompt](prompts/backstage.md), byte for byte, the
measures, the [analysis](../setup-ab/harness/analyze.py), five runs per arm, the order S B B S S B B S S B, the
[rules for failed and dropped runs, and the 60-minute limit](../setup-ab/README.md#4-the-bar), and the definition of
[work outside the container](../setup-ab-2/README.md#3-the-bar). Earlier files are used from where they are, unedited.

## 2. What differs

| | Round 3 | Round 4 | Why |
|---|---|---|---|
| Seikika | Commit ede975c7 | Commit [6f99a703](https://github.com/seikika/seikika/commit/6f99a703aef8844c0fbb387590ae6105969df116), built and packed the same way | It holds the [change under test](https://github.com/seikika/seikika/pull/865): `seikika install` fetches the connectors and OpenFGA, `init` no longer needs an administrator, and the server log is plain text. It also holds merged work that round 3 led to: `init` lists people, a 404 explains the slash in an entity ID, and `--detach` waits until the entities are read. Other merged work is in it too. Its programs report 0.18.0, which has no release yet |
| What Seikika's machine holds | `/downloads` has every program and OpenFGA | `/downloads` has the CLI only | Once this is released, an operator will need only the CLI. `seikika install` gets the connectors from [a stand-in for the release](harness/mirror.py) on the machine's loopback address, because this build has none, and OpenFGA from GitHub |
| Seikika's [prompt](prompts/seikika.md) | "the Linux programs built from this source, and the OpenFGA 1.22.1 server" | The CLI, and two sentences on the stand-in | It says what the machine holds. The rest is unchanged |
| Seikika's guide | Four programs and OpenFGA to put on `PATH`, an administrator to name, `deploy.md` for running it | One program, a token for a program, how to stop and restart, and the policy review before the start. It also prints each owner, shows how to write an entity ID in an address, and has no separate `validate` step | Part of the change, and round 3's friction |
| Backstage's [guide](guides/backstage-catalog-files.md) | A link for running it as a service | How to stop it, start it again with the same token, and let the system do that. What the log's warnings mean | A fact that saves one arm a page must be in both guides. The warnings are round 3's friction (§6) |
| Host log | Looked for shells that run `eval`, and missed four calls | [Logs every process](harness/hostlog.py) that the agents' runtime starts | Round 3's adjudicator could not rule out work in the gap |

From Seikika's source we remove what round 3 removed, plus what now holds round 3, the decision
that cites its result, and `.seikika/results.json`, which names the earlier rounds ([prepare.sh](harness/prepare.sh)).

## 3. The bar

| | Holds if | Fails if |
|---|---|---|
| **T1, time** (primary) | Seikika's median wall time is lower, and the test passes | Backstage's is lower, and the test passes |
| **T2, tokens** | The same, for total tokens | The same |
| **T3, calls** | The same, for tool calls | The same |

Each is tested with an exact two-sided Mann-Whitney test at 0.05 after a Holm correction over the three.
Anything else is inconclusive. If fewer than four runs of an arm pass the grader, all three are
inconclusive, and the first thing the result says is that agents could not reliably set that product up.

**Any claim states all four rounds together, losses first.** This is the fourth test of one question at 0.05, so the
chance that luck wins at least one round on a given measure is up to about 10%.

**What a win would allow:** on this catalog, model and machine, fresh agents with these two guides needed less time, or
fewer tokens or calls, with an unreleased Seikika build whose connectors came from a local stand-in, after three rounds without a win.

**Two more faults drop a run,** besides [round 1's](../setup-ab/README.md#4-the-bar): the release stand-in does not answer, or GitHub or the
network proxy refuses or cuts off a download that the product's guide asks for. The logs have to show it. This holds for both arms.

**No claim compares the rounds.** Both guides and Seikika changed. The numbers may be set side by side, never tested or
called an improvement.

**We plan no fifth round on this task and catalog**, whatever this one says. After four, another one would say more about our
persistence than about the products. A later test uses another catalog.

## 4. Runtime

Every agent is a Claude Code 2.1.358 subagent of type `general-purpose` on the model
`claude-opus-5-6`, started from one session, which has the reasoning effort `medium`. No model or
effort is set for the agent, so it takes the session's.

## 5. Limits, written before the run

The limits of [round 1](../setup-ab/README.md#6-limits-written-before-the-run),
[round 2](../setup-ab-2/README.md#5-limits-written-before-the-run) and
[round 3](../setup-ab-3/README.md#5-limits-written-before-the-run) apply, except where §2 changes them.
The ones that matter most:

- **This is the fourth time on one task, and Seikika was changed after each.** The changes serve any directory of catalog files, but
  the same catalog showed the gaps.
- **Seikika's connectors come from the same machine**, so their download takes less time than from GitHub. The package and OpenFGA do come from
  GitHub. Backstage's packages are in the machine's caches, so its arm downloads almost nothing.
- **Faster updates apply only to checkouts on local disk.** A portal that reads GitHub still waits for its interval.
- **We wrote both guides and the product change.** Both guides name details of this catalog's layout.
- `seikika init` writes files that a Backstage operator copies from a guide. That is a product difference, and
  `create-app` is Backstage's counterpart.
- A catalog that fits neither guide, and the protocol's rule of two repositories, are not met, as in earlier rounds.
- Wall time includes the waiting and the checks that agents choose to do.
- Every agent has this repository's `AGENTS.md` in its context, which favors Seikika.
- The runtime keeps no transcripts, and the usage figures are copied by hand from its report for each agent.
- Five runs per arm find a shift of 2.7 standard deviations four times in five, so modest differences are missed. One catalog, one model, one machine.
- No web interface or browser sign-in is graded.

## 6. Before the freeze

An independent agent [reviewed this design](REVIEW.md). Then both guides are run by script, and one unscored practice run per
arm follows. A practice run may change Backstage's guide, the prompt or the harness only to correct something untrue, or something that
stopped or misled the agent. The same reading is applied to both arms, and any change is followed by a new practice run of that arm. Seikika's
commit stays, and its guide with it. Nothing changes because of who is ahead.

**Can the measures move at all?** In round 3 no Seikika run was within three calls of a Backstage run. Seikika's agents spent one or two calls on
a first `init`, unpacking and `--help`, one or two on `deploy.md` or `access.md`, and sometimes one on creating a database. The change can
remove about three of eleven calls, so T3 will probably not be won and may be lost again. T2 depends mostly on pages read, and the
prompt sends Seikika's agents to an `AGENTS.md` of about 29 KB against Backstage's 9 KB.

What round 3's Backstage agents reported, and what this round does about it:

| Friction | Runs | Now |
|---|---|---|
| Repeated warnings about localhost in the log | b1, b3, b5 | The guide says what they mean |
| Own ways to stop and restart the app | b2, b3, b5 | The guide has a command for both |
| Removals take 20 to 39 seconds | 5 of 5 | Not a matter for a guide: Backstage removes what it no longer finds in a later pass. The guide says how long it takes |
| No PyYAML or `psql` on the machine | b1, b2 | Kept for both arms. Seikika's agents met it too |

| Practice run | What it showed | What we changed |
|---|---|---|
| d1, Seikika, 126 s, 66,603 tokens, 8 calls | One `init`, one `install`, no page read besides the guide. It installed a PostgreSQL client from npm for its own check | Nothing |
| d2, Backstage, 194 s, 61,525 tokens, 5 calls | The guide worked as written, with its commands for stopping and starting | Nothing |

Both passed the grader, and the host log has every call of both. They suggest that Seikika needs less time, and Backstage fewer tokens and
calls. The rows are in `results/runs.tsv` with `scored` set to `no`. Nothing changes after the freeze.

## 7. Prepare and replay

Lay out round 1's materials first ([its §7](../setup-ab/README.md#7-prepare-and-replay)) in `$ROUND1`
(default `/srv/sb`). Build Seikika's embedded pages with `pnpm build`, and its programs with
`cargo build --release --locked --bins` in a clean checkout of the commit in §2, then:

```bash
python3 harness/render.py --check
harness/prepare.sh 6f99a703aef8844c0fbb387590ae6105969df116 /path/to/target/release
harness/run.sh up s1 seikika       # then launch one agent with prompts/seikika.md
harness/run.sh finish s1 seikika
python3 ../setup-ab/harness/analyze.py results/runs.tsv
```

The designer's command that finishes a run starts while the host log is still open. Lines that hold that command, `next.sh`, are removed from each host log.

## Reading the completed study

This note was added after the run. The study follows the [DX Benchmarks design](../../docs/design/dx-benchmarks.md).
