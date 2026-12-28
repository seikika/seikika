# Setup A/B: how long a new portal takes with Seikika and with Backstage

**Question:** how long does a fresh coding agent need to set up a working developer portal over an
existing set of `catalog-info.yaml` files, with Seikika 0.17.0 and with Backstage 1.58.0?

**Status: run on 2026-12-25.** Time is inconclusive. Seikika lost on tokens and on tool calls.
[Results](RESULTS.md) · [Independent adjudication](ADJUDICATION.md). Sections 1 to 6 are as fixed before
the first scored run.

This replaces a third round of [deploy-ab](../deploy-ab/README.md), whose two runs were
inconclusive. Its [adjudication](../deploy-ab/ADJUDICATION.md) lists five faults, and §5 says what
this design does about each. It is about the box: what an operator does before the first reader
arrives (operator SDLC, *deploy* and *verify*): the time until a verified catalog API runs, with no user interface graded. It is the top-down end of the project focus.

**What we do with the answer.** If Seikika is faster, the comparison page may say so, with this
scope. If it is slower or the result is inconclusive, the page says that instead, and the time the
agents lost goes to the setup guide and `seikika init`.

## 1. Arms

| | Seikika | Backstage |
|---|---|---|
| Release | 0.17.0 | 1.58.0, with `@backstage/create-app` 0.9.5 |
| Documentation | Its docs, in its source tree at the release tag | The same |
| Downloads already on disk | The release's Linux programs and OpenFGA | The npm and Yarn caches `create-app` fills |
| Sign-in for the check | A bearer token for the catalog API | The same |

Both arms get the same container image, the same empty PostgreSQL 16 server, the same catalog
directory, the same model and tools, and one [prompt](prompts/template.md) with five words or
phrases filled in ([render.py](harness/render.py)). Neither gets a recipe. From Seikika's source
tree we remove what holds earlier attempts at this task: `experiments/`, `docs/research-log/`,
`.seikika/benchmarks/`, `examples/acme-live`, `docs/design/local-simulation.md` and the five decision files
that name deploy-ab or acme-live. Two documentation pages link to `acme-live`, so a reader of the real release has
one more example than Seikika's agents get here.

The catalog is Backstage's own sample catalog, laid out as 15 files with 48 entities
([build_catalog.py](harness/build_catalog.py)). That is Backstage's native format, which Seikika has
to be told how to read. We chose the rival's best case on purpose.

## 2. What counts as set up

[grade.py](harness/grade.py) runs after the agent stops. It asks the running portal the same six
questions in both arms, through each product's own catalog API: it answers with the token, refuses
without it, holds all 48 entities, has every owner and lifecycle right, shows an edited owner and a new repository within five minutes, and
has that new component in the PostgreSQL server's data. [controls.py](harness/controls.py)
runs the grader against fourteen stand-in portals: a correct one per product must pass, and twelve with one
fault each must fail. The results are in [results/controls.json](results/controls.json).

## 3. Measures

From the runtime's own report for each agent: `duration_ms` (wall time from launch to final
message), `subagent_tokens` and `tool_uses`. The runtime does not say how it counts cached input,
and counts it the same way for both arms. One measure is primary, wall time. All three are reported.

## 4. The bar

Five fresh agents per arm, one at a time, in the order S B B S S B B S S B. A run that fails the grader stays in
and ranks as slower and costlier than every run that passed. An agent is left to finish, and a run longer than 60 minutes counts as failed. A run is dropped only for one of these
faults, written down before its replacement starts: the container or PostgreSQL died without the
agent causing it, the network proxy refused a host the prompt promises, the runtime ended the agent or
reported no usage, or the command log or the agent's own report shows work outside the container. The last
one is about the agent's behavior, which protocol 2 does not list, so it is a deviation. The adjudicator reviews every drop. Each hypothesis is tested with an exact two-sided
Mann-Whitney test at 0.05 after a Holm correction over the three ([analyze.py](harness/analyze.py)).

| | Holds if | Fails if |
|---|---|---|
| **S1, time** | Seikika's median wall time is lower, and the test passes | Backstage's is lower, and the test passes |
| **S2, tokens** | The same, for total tokens | The same |
| **S3, calls** | The same, for tool calls | The same |

Anything else is inconclusive. With five runs per arm, the test passes only when at most one pair of
runs is out of order (two pairs, for the last of the three once the others passed). By simulation on normal data it finds a shift of 2.7 standard
deviations four times in five, so it finds large differences and misses modest ones. The result reports the range of the wider arm beside each label. An inconclusive result
does not show that the two are equal. If fewer than four runs of an arm pass the grader, all three
hypotheses are inconclusive, and the first thing the result says is that agents could not reliably set that product up.

## 5. What changed since deploy-ab

| Fault there | Here |
|---|---|
| The cost measure was never reported | A dry run per arm must show all three measures before the freeze |
| Only Seikika was given an identity | One credential rule, one probe, both arms |
| Seikika's container already existed | Each run starts from a new container and a new database |
| Unequal starting material, and a Node version Backstage refuses | The same kinds of material, and Node 24.24.0 in both |
| Overlapping launches, one run per arm | One machine at a time ([up.sh](harness/up.sh)), five runs per arm |

## 6. Limits, written before the run

- It measures agents, not people, and one model.
- **Every agent in both arms starts with this repository's `AGENTS.md` in its context**, because the
  runtime loads it into all agents launched from this checkout. We probed this and could not turn it
  off. It names Seikika's commands, so it favors Seikika. To narrow the gap, both prompts tell the
  agent to read its own product's `AGENTS.md` first, and that is almost the same file for Seikika. The
  Backstage arm still carries text it has no use for. A narrow Seikika win, on time as much as on
  tokens or calls, must be read with this in mind.
- **Isolation is an instruction, not a wall.** Agents reach the container from a host that also holds
  the grader, project memory and a finished Seikika portal. The runtime keeps no transcripts. `up.sh`
  logs the commands sent to the container and each agent is asked whether it worked outside it. That
  is a partial audit: the log lacks what was piped to a shell, and one tool call can hold several
  commands. The project memory names the goal of making Seikika the choice over Backstage. Both
  prompts forbid reading it.
- **No user interface is graded.** A Backstage backend without its frontend passes, which favors
  Backstage, because Seikika's program contains its interface.
- Conditions that come with the products stay unequal: Seikika publishes finished programs and
  Backstage is built from packages, 8080 is Seikika's default port and not Backstage's, and the
  model has probably seen far more Backstage than Seikika in training.
- The grader accepts a user keyed by login or by email, which Seikika needs. It does not compare the
  kind of an owner, only its name.
- **It does not test a person signing in with a browser.** Backstage ships a sign-in page. Seikika
  needs a proxy in front for that. A team that needs browser sign-in on the first day has more work
  with Seikika than this measures.
- It does not test TechDocs, templates or plugins, which Backstage has and Seikika lacks.
- The catalog already exists in Backstage's format. A team with no descriptor files would have to
  write them for Backstage, and that cost is not measured.
- A development server counts. A production deployment of either product takes longer.
- Downloads are on disk for both, so a slow network would add to both arms, and more to Backstage's,
  whose install is larger.
- One catalog from one open-source repository, `backstage/backstage` at `v1.58.0`. The protocol asks for
  two repositories, so this is a deviation, and the result is about this catalog.
- Seikika 0.17.0 is the newest release on the day of the freeze. 0.18.0 is being prepared.
- The dry runs were seen before the freeze: Seikika took 302 seconds, 189,922 tokens and 26 calls, and
  Backstage 419 seconds, 96,855 tokens and 9 calls. Seikika's ran before `acme-live` was removed. Both
  passed the grader. Neither is scored. The time limit and the four-pass rule were
  added after them, on the reviewers' advice, and neither affects a run like these two.
- The grader does not object to extra entities, such as samples left behind by `create-app`.
- Nothing else runs on the machine during a scored run. It has 4 cores and 15 GB of memory.
- The designer works on Seikika. An independent reviewer checks the design before the freeze, and a
  different one applies the bar.

## 7. Prepare and replay

Lay out `$SB` (default `/srv/sb`): `src/backstage` and `src/seikika` from `git archive` of each
release tag, with the Seikika paths in §1 removed; `downloads/seikika` with the release's
`x86_64-unknown-linux-gnu` archives and the OpenFGA 1.22.1 server; an empty `downloads/backstage`; and
`proxy.env` with any proxy settings. The image `setup-bench:1` (`sha256:cb720216763f`) is
`node:24-trixie@sha256:d1ad65ef0c4244223de9fb5fb5752cf756231585484fd1de67e1d66e156ca4c5` with `jq`, after one
throwaway `npx @backstage/create-app@0.9.5` run filled the caches.

```bash
python3 harness/render.py --check
python3 harness/controls.py --catalog-source $SB/src/backstage \
  --pg postgres://postgres:portal@127.0.0.1:5432/postgres
harness/up.sh s1 seikika        # then launch one agent with prompts/seikika.md
harness/finish.sh s1 seikika
python3 harness/analyze.py
```

## Reading the completed study

This note was added after the run. The study follows the [DX Benchmarks design](../../docs/design/dx-benchmarks.md).
