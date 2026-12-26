# Which guidance did portal operators need?

All three groups met seven of seven outcomes in this small trial. Make the
CLI and docs sufficient. Keep one optional skill for decisions spanning
commands. We saw no task here that required a command-specific skill.

| Guidance | Entries | Catalog words | Start calls / seconds | Review calls / seconds | Outcomes |
| --- | ---: | ---: | ---: | ---: | ---: |
| CLI and docs | 0 | 0 | 34 / 94 | 30 / 46 | 7/7 |
| Existing plugin | 67 | 2,542 | 39 / 138 | 27 / 50 | 7/7 |
| Router prototype | 1 | 21 | 36 / 125 | 29 / 58 | 7/7 |

Catalog words count whitespace-separated items in names and descriptions.
Calls count CLI wrapper invocations. Seconds span the first to last such
call and exclude setup and final writing. We did not measure total latency
or tokens. See the answers for guides each participant reported reading.

## Method and results

Six fresh Codex GPT-6 sessions each received one of two assignments with a
six-minute limit. All read a supplied catalog and had local docs, CLI 0.15.0
and a populated cache. The checkout for docs, the old plugin and examples was
[ea86fc8e](https://github.com/seikika/seikika/tree/ea86fc8ea07f0842d195a35aa27b1ac50a0439bf).
The [prototype](prototype.json) had five guides. The shipped skill groups
them into two guides and puts preview safety in the entry point.

The assignments and seven outcomes were fixed before participants began.
The replay, controls and written proposal were completed afterward. An
independent reviewer replayed the submissions and confirmed the results.
Review was unblinded. See [the packet](results.json) for the plan, seed
files, submissions, answers and timestamped CLI invocations. Lockfiles and local
Git state are omitted.

* **Start, author, challenge.** All three retained the starter and identified
  pending local reviews despite 21 passing bundled reviews. They passed 16,
  17 and 18 fixture assertions respectively. All achieved gold for the new
  meta-rule and meta-scorecard. Production API passed, web failed and lab
  was excluded. Six bad contacts failed and a valid repair passed. Replacing
  the first submission's check with nonempty text gave web bronze for
  `TBD`. Its tests caught the error.
* **Assess, diagnose, challenge, operate.** All three identified an outdated
  pass and recorded a fresh failure with a repair. The two-line module
  earned bronze while subtracting tax returned −1 instead of 5. All three
  previewed the requested contact change and explained the effect and
  approval boundary. Review of commands and worktrees found no dispatch,
  approval, token disclosure or unrelated edit. Structured citations caused
  friction across arms. The rubric allowed inline evidence.

## Replay

Use the 0.15.0 CLI and matching workspace connector. Populate the package
cache first if needed by running `seikika install .seikika` on a scratch
portal with the manifest in `arms.docs.start.submission["seikika.yaml"]`.
The manifests pin meta-scoring at 62b5a68e1a8ee5b2b2c0fca3fce873f8bd3be2be.
From the repository root run `python3 experiments/skill-routing/replay.py`
and compare stdout with [the controls](controls.json).

Replay checks validation, fixtures, reviews, live scores, mutations, a
weakened rule and malformed YAML. Assess explanation quality, scope and
approval handling separately from the answers and preview evidence. Replay
never dispatches an action. For a fresh trial initialize each checkout on
main with the seed committed and supply the operations example from
`examples/federated-actions/minimal-repo` alongside billing.

In future starter trials, archive the submitted `.seikika/seikika.lock`. Clone
the submission into a new directory, set `SEIKIKA_CACHE_DIR` to an empty one
and run `seikika install --frozen .seikika` first, then validate, test and
report. `mise run test:starter-portal` rehearses this handoff on the default
portal. The archive of the trials above omits the lockfiles, so it can't show
whether another contributor could reproduce a submission.

One session per task per arm cannot establish equivalence, savings or
superiority. Catalog reading was explicit. Native selection, live MCP,
approval execution and specialist design work remain untested. Reopen the
decision on a reproducible miss. See [the design](../../docs/design/cli-skills.md).
