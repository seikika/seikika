# Setup A/B, round 2: the same task after Seikika's largest gap was closed

**Question:** how long does a fresh coding agent need to set up a working developer portal over an
existing set of `catalog-info.yaml` files, with a development build of Seikika and with Backstage
1.58.0, when each product's documentation holds a guide for this task?

**Status: complete.** Frozen and run on 2026-12-25. Seikika lost on tool calls, and time and tokens were inconclusive ([results](RESULTS.md),
[adjudication](ADJUDICATION.md)). Sections 1 to 6 were fixed before the first scored run. Only this paragraph changed since.

[Round 1](../setup-ab/README.md) found no difference in time, and Seikika lost on tokens and tool calls
([results](../setup-ab/RESULTS.md)). Those results stay as published. Every Seikika agent there wrote a
reader for groups and users, because no connector read them from files. That gap is now closed
([#836](https://github.com/seikika/seikika/issues/836)), so this round runs both arms again. It is about
the box, the operator SDLC and the top-down end, as round 1 was.

**What we do with the answer.** The comparison page gives this round's result beside round 1's, win
or lose, with this scope. A loss or an inconclusive result sends the time that agents lost to the
setup guide.

## 1. Same as round 1

The task, the catalog, the six outcomes, the [grader](../setup-ab/harness/grade.py), its
[controls](../setup-ab/harness/controls.py), the machine image, PostgreSQL, the
[prompt template](../setup-ab/prompts/template.md), the measures, the
[analysis](../setup-ab/harness/analyze.py), five runs per arm, the order S B B S S B B S S B and the rules for
failed and dropped runs. Round 1's files are used from where they are, unedited.

## 2. What differs

| | Round 1 | Round 2 | Why |
|---|---|---|---|
| Seikika | 0.17.0, as published | Commit [7c65aa84](https://github.com/seikika/seikika/commit/7c65aa8454bfdaf2469777d3bf491be109241471), built with the release profile and packed the same way | The change is not released yet |
| Seikika's documentation | At the release | At that commit. It includes [a guide for this task](../../npm/site/src/content/docs/operators/catalog-files.md) and an example portal | Part of the change |
| Backstage's documentation | At the release | The same, plus [a guide for this task](guides/backstage-catalog-files.md) that we wrote, linked from two pages | Equal help, below |
| Prompt | Both arms run a release, and the prompt names the documentation's directory | Two phrases changed because one arm runs a build. A third names the guide for this task, in both arms ([render.py](harness/render.py)) | True for both arms, and neither has to find its guide |
| Host commands | Not recorded | [Logged](harness/hostlog.py) | Round 1's adjudicator asked for it |
| Runtime | Recorded after the run | Recorded in §4 | A review of round 1 asked for it |

**Equal help.** Seikika's new guide covers this task almost step by step. Backstage has no such page,
and some of its agents in round 1 lost time to unpacking the production build over the source. The
guide we added for Backstage gives the whole configuration and every command, past that trap. It takes
the shortest route that passed in round 1, two `file` locations and no code. An optional section adds
a module, based on what a round 1 agent wrote, for teams where one broken file must not stop the others.
The task does not ask for that and the grader does not test it. Without this guide, the round would
compare a recipe with none. Backstage's real documentation is worse for this task than what its arm gets here.

The guides differ in fit. Backstage's already names port 8080, `org.yaml` and the `postgres` user. Seikika's
agents must add `org.yaml` to `paths`, choose an administrators' group and find a member's email.
Its guide also says to run `createdb`, which the machine lacks. They can use the database that exists,
or create one another way.

**Trials.** Before the freeze we ran each guide's commands by script on an empty machine, with the paths,
group, person and database of this catalog filled in. Both portals passed the grader
([Backstage](results/trials/backstage.json), [Seikika](results/trials/seikika.json)). No agent took part, and nothing is scored.

From Seikika's source we remove what round 1 removed, plus what now holds this task's catalog or
round 1's results: `examples/backstage-migration`, which is a portal over the same sample catalog, round 1's assessment,
and the comparison page's section about round 1 ([prepare.sh](harness/prepare.sh)).
`examples/backstage-files` stays: it is the guide's example, over three small repositories of its own.

## 3. The bar

As in round 1 §4. Each hypothesis is tested with an exact two-sided Mann-Whitney test at 0.05 after a
Holm correction over the three.

| | Holds if | Fails if |
|---|---|---|
| **R1, time** (primary) | Seikika's median wall time is lower, and the test passes | Backstage's is lower, and the test passes |
| **R2, tokens** | The same, for total tokens | The same |
| **R3, calls** | The same, for tool calls | The same |

Anything else is inconclusive. If fewer than four runs of an arm pass the grader, all three are
inconclusive and the first thing the result says is that agents could not reliably set that product up.

**No claim compares the rounds.** Both products' documentation changed, and so did Seikika. A smaller or larger number than in
round 1 may be described, never tested or called an improvement.

**Work outside the container** means getting information or a result for the task from the host. These
are work, always: reading a host file the agent did not write in that run, such as anything in this
repository, `/srv` or project memory, and running a product, a package manager or a request to the
portal on the host. These are not work: waiting (`sleep`), limiting time (`timeout`), filtering or
formatting the output of the agent's own `docker exec`, text or a temporary file the agent wrote and passes into the container
with `docker exec` or `docker cp`, and reading back its own output. A run with such work is
dropped and replaced, as in round 1. The adjudicator decides from the logs, and says which command decided it.

## 4. Runtime

Every agent is a Claude Code 2.1.358 subagent of type `general-purpose` on the model
`claude-opus-5-6`, started from one session, which has the reasoning effort `medium`. No model or
effort is set for the agent, so it takes the session's.

## 5. Limits, written before the run

Round 1's [limits](../setup-ab/README.md#6-limits-written-before-the-run) apply, except where §2 changes them. The ones that
matter most, and the new ones:

- **It measures following a guide, more than finding a way.** Both guides nearly give the answer. A team
  whose catalog differs from the guide has more work than this shows.
- **Seikika's change was made because of round 1.** The connector and the guide follow Backstage's file format and its
  public catalog of 300 entities, not this harness. Still, this is the task that showed the gap, so a win says that the gap is closed for a
  catalog like this one, not that Seikika is easier in general.
- **We wrote both guides.** A Backstage maintainer might write a shorter one. The fit audit has to compare them.
- **Neither product meets an unseen problem.** Round 1 informed both guides.
- The build is not a release. The result is about this commit. The mapping package that its guide includes comes from
  GitHub at `v0.17.0`, as the guide says.
- The grader does not check product versions, so the adjudicator looks for them in the logs.
- Wall time includes the waiting that agents choose to do.
- Every agent in both arms has this repository's `AGENTS.md` in its context, which favors Seikika.
- The runtime does not keep transcripts, and the usage figures are copied by hand from its report for each agent.
- Five runs per arm find only large differences.
- One catalog, in Backstage's own format, and one model. No web interface or browser sign-in is graded.
- The designer works on Seikika and wrote the change under test. An independent reviewer checks the
  design before the freeze, and a different one applies the bar and audits the fit.

## 6. Before the freeze

An independent agent reviewed this design. [Its four blocking problems](REVIEW.md) were fixed. Then one unscored practice
run per arm showed that the prompts, the logs and all three measures work. Both passed the grader, and both changed something:

| Practice run | What it showed | What we changed |
|---|---|---|
| d1, Seikika, 813 s, 122,077 tokens, 19 calls | A restart with the portal's path spelled another way answered 503 until the first spelling came back. The error hid the reason | The product, for every portal on Postgres: the commit in §2 fixes it. The guide says what to do without a PostgreSQL client |
| d2, Backstage, 422 s, 80,209 tokens, 10 calls | The agent did not open the added guide, wrote its own module and built twice | The prompt names the guide, in both arms |

This is tuning on practice runs, for both arms, before the freeze. A second practice run per arm checked the changed
materials, and nothing changed after them: d3, Seikika, took 468 seconds, 95,956 tokens and 13 calls, and d4, Backstage, 358 seconds,
69,682 tokens and 7 calls. So we freeze this design expecting that Seikika may lose. d4's agent used the guide's optional
module although the task does not need it. All four are in `results/runs.tsv` with `scored` set to `no`. Nothing changes after the freeze.

## 7. Prepare and replay

Lay out round 1's materials first ([its §7](../setup-ab/README.md#7-prepare-and-replay)) in `$ROUND1`
(default `/srv/sb`). Build Seikika's embedded pages with `pnpm build`, and its programs with
`cargo build --release --locked --bins` at the commit in §2, then:

```bash
python3 harness/render.py --check
harness/prepare.sh 7c65aa8454bfdaf2469777d3bf491be109241471 /path/to/target/release
harness/run.sh up s1 seikika       # then launch one agent with prompts/seikika.md
harness/run.sh finish s1 seikika
python3 ../setup-ab/harness/analyze.py results/runs.tsv
```

## Reading the completed study

This note was added after the run. The study follows the [DX Benchmarks design](../../docs/design/dx-benchmarks.md).
