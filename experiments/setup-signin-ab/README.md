# Setup with sign-in A/B: a portal people can use, from two starting points

**Question:** how long does a fresh coding agent need to set up a developer portal with browser sign-in, an API token and
PostgreSQL, with a development build of Seikika and with Backstage 1.58.0, when each product's documentation holds an equally complete guide?

**Status: complete. [Results](RESULTS.md), [adjudication](ADJUDICATION.md).** The rest of this page is as it was frozen on 2026-12-27, before the first scored run.

The four earlier rounds ([1](../setup-ab/RESULTS.md), [2](../setup-ab-2/RESULTS.md), [3](../setup-ab-3/RESULTS.md), [4](../setup-ab-4/RESULTS.md)) used one catalog and had
no sign-in. **Over their twelve tests Seikika lost seven, won one, and four were inconclusive.** They stay as published. The last one ruled out a fifth round on that task and
catalog, so this is another task on another catalog. It is about the box, the operator SDLC and the top-down end.

**What we do with the answer.** The comparison page gives the result beside the four others, losses first, with this scope. The time that agents lost goes to the product.

## 1. The task

An agent gets a container with nothing set up, an empty PostgreSQL 16 server, an OpenID Connect provider, a browser it can call, its product's source and guides,
and one of two starting points made from the public files of one organization:

| Start | What is there | What the portal must hold |
|---|---|---|
| `files` | 31 repositories with a `catalog-info.yaml`, and one file with groups and users | 70 components, 15 groups, 12 users, and later edits within five minutes |
| `plain` | 20 repositories with a README and a CODEOWNERS file, and a JSON list of teams and members | 20 components owned by their teams, 15 groups, 12 users |

The people are made up. The teams, components and owners are real. We took `Location` entities and empty `links:` out of the descriptors, because Backstage cannot serve them from
these files alone. In this catalog that was one repository's list of further files. The change helps Backstage. [Template](prompts/template.md), and the prompts:
[Seikika, files](prompts/seikika-files.md) · [Seikika, plain](prompts/seikika-plain.md) · [Backstage, files](prompts/backstage-files.md) ·
[Backstage, plain](prompts/backstage-plain.md). `{RUN}` is the only part that changes between runs.

[grade.py](harness/grade.py) checks eight to ten outcomes, all of them named in the prompt, the same way for both products. [controls.py](harness/controls.py) runs it against
stand-in portals that are right except for one thing. [Their verdicts](results/controls.json).

## 2. The arms

| | Seikika | Backstage |
|---|---|---|
| Version | Commit `4d1e88aa`, built with `cargo build --release --locked`. It reports 0.19.0, and is not released | 1.58.0, from `@backstage/create-app` 0.9.5 |
| Guides | `operators/catalog-files.md` and `operators/browser-sign-in.md`, as in the commit | [Our guide](guides/backstage-catalog-files.md), added to its documentation, and its own `auth/oidc.md` |
| On the machine | The CLI. `seikika install` gets the connectors from a stand-in for the release, and OpenFGA from GitHub | Its npm and Yarn packages, already in the caches |

Backstage has no guide of its own for this task, so we wrote one with the same parts as Seikika's: descriptor files to start from, sign-in, removal of the
guest sign-in, a token that can only read, who may define groups and users, a restart after a crash, and what goes wrong. Before the freeze, a [script](harness/follow.py) followed both guides word for word on this
catalog from the `files` start. Both portals passed every check ([Seikika](results/guides/seikika.log), [Backstage](results/guides/backstage.log)). An independent agent [reviewed this design](REVIEW.md).

**Where the product change came from.** A [pilot](../../docs/research-log/2026-12-26-fresh-agents-set-up-a-portal-with-sign-in.md) with eight agents, on the catalog of another
organization, showed what cost steps. Seikika then changed: the server starts again after a crash, `serve` creates its database, `init` takes the owner, a static
token without its prefix stops the start, and one guide covers the whole path. Each serves any operator. **The product change was finished in 3c996035 before this catalog was fetched**, so it
cannot have been fitted to it. Three later commits changed a test, a generated list of options, the research log and a line break in one command of the guide, and took back a change to the server's log. It was fitted to this task, which is a limit (§5).

## 3. The bar

Six fresh agents per product and start, 24 runs, one at a time, with nothing else running on the machine. The [order](order.tsv) has all four cases once in each block of four, shuffled with a fixed
seed ([order.py](harness/order.py)).

| For each start | Holds if | Fails if |
|---|---|---|
| **Time** | Seikika's agents needed less, and the test passes | Backstage's needed less, and the test passes |
| **Tokens** | The same | The same |
| **Tool calls** | The same | The same |

Wall time, total tokens and tool calls are what the runtime reports for the agent. Each of the six tests is an exact two-sided Mann-Whitney test at 0.05 after a Holm correction over all six
([analyze.py](harness/analyze.py)). The result also gives the range of the wider arm. Anything else is inconclusive, which does not show that the products are equal.

- **A run that fails the grader, or takes over 60 minutes, stays in** and ranks behind every run that passes. If fewer than five of the six runs of a product pass from a start, that start's three tests
  are inconclusive, and the first thing the result says is that agents could not reliably set that product up.
- **A run is dropped only for a fault of the test,** written down before its replacement starts: a container that dies without the agent causing it, a network proxy or GitHub or npm that
  refuses or cuts off what the guide asks for, a sign-in provider or browser that does not answer, less than 12 GB of free disk at the start or a full disk, the runtime ending the agent or
  reporting no usage, or an agent that works outside its container. The command logs have to show it. The replacement has the same case and runs last.
- **What the bar can find:** with six runs each, by simulation on normal data, a shift of 2.0 standard deviations four times in five for the last test in the
  correction, and of 2.9 for the first. Modest differences will be missed.
- **What a win would allow:** on this catalog, model and machine, fresh agents with these guides needed less time, or fewer tokens or calls, from that starting point, with an unreleased Seikika
  whose connectors came from a local stand-in. Any claim gives the four earlier rounds too, losses first. "Easier" is not claimed from any result.

## 4. Runtime

Every agent is a Claude Code subagent of type `general-purpose` on the model `claude-opus-5-6`, started from one session, with no model or effort set for it, so it takes the session's, which is `medium`. The runtime is Claude Code 2.1.358. Its first message is
"Your whole task is in the file $SB/runs/RUN/prompt.md on the host. Read it once with `cat`, then do exactly what it says."

The designer is the agent that wrote the design, the harness, both guides and the product change. The adjudicator will be a fresh agent that did none of it. It applies the bar to the raw results and writes the outcome.

Two practice runs from the `plain` start, at the same time and beside other work, showed that the runtime reports all three measures and that both prompts can be followed. Seikika took 125 s, 73,522 tokens and
6 calls, and Backstage 302 s, 83,805 tokens and 7 calls. Both passed. Nothing was changed after them. Both agents wrote their own generator of catalog files, and neither guide has one.

## 5. Limits, written before the runs

- **We designed the task, wrote both guides and changed Seikika after a pilot on the same task.** The catalog is new, the task is not.
- Seikika's guide and product were made for each other over five rounds. Backstage's guide works around the product it has.
- Seikika's programs come finished, and Backstage's app is created and built. That is how each product is delivered, and most of the time difference will come from it.
- Seikika's connectors come from the same machine, and OpenFGA from GitHub. `seikika install` also clones a package from GitHub. Backstage's own packages are cached, and it downloads the two that its guide adds.
- One organization, one model, one machine with four cores, an OpenID Connect provider written for the test, and a loopback address without HTTPS.
- Both guides use the layout of this task: `org/org.yaml`, and port 8080 on a loopback address.
- github.com is reachable, and the earlier results are public there. The command logs are searched for them after each run.
- Templates, plugins, documentation sites and upgrades are not graded. Backstage has far more plugins.
- Every agent has this repository's `AGENTS.md` in its context, though its prompt says that the rules there do not apply.
- The runtime keeps no transcripts. The usage figures are copied by hand from its report for each agent. The commands are logged. We publish the grades and the figures, and keep the logs, which hold the organization's files.
- Wall time includes the checks and waiting that an agent chooses.
- An agent can learn from its product's name what we hope for. Nobody is blinded.

## 6. Prepare and replay

Everything is laid out in `$SB` (default `/srv/j`):

```bash
docker build -t jbench:1 $SB/image          # harness/Dockerfile, the proxy's ca.crt, a jq program and PyYAML in whl/
harness/pack.sh CHECKOUT CHECKOUT/target/release
harness/build_catalog.py RAW $SB/CATALOG/out
harness/run.sh up r01 seikika files         # then launch one agent
harness/next.sh r01 SECONDS TOKENS CALLS
harness/analyze.py
harness/controls.py RUN                     # on a machine that no agent used
```

`$SB/src/backstage` is a checkout of the tag v1.58.0 with our guide at `docs/getting-started/catalog-files.md`. RAW has one directory per repository with the files it publishes. We do not name
the organization here, because it has no part in this. The digests of the two starting points are in [catalog.sha256](catalog.sha256), and the maintainers have the list of repositories.
