---
date: 2026-12-27
---

# Fresh Backstage templates, after publishing to GitLab and other places

Of 324 fresh public templates that a current Backstage scaffolder completes, 130 run in Seikika unchanged and 71
after an edit or a setting. 118 need something that is not supported, and 5 ran with a different result. On the
strict metric, 59.6% are compatible, weighted by repository.

**The fresh templates are easier than the first ones.** The first round's build, which scored 46.3% on its own
templates, scores 54.2% on these. The work since then is therefore worth 5.4 points here, not 13.

## The comparison

The [first round](./2026-12-27-public-backstage-templates-in-seikika.md) used up its kept-back half. A second
search gave 649 templates from 474 repositories that the first corpus does not have. They are in
`corpus/fresh.tsv`. The method and the metric were
[registered](../../experiments/backstage-templates/README.md#the-second-round) before anything was compared, and
the code was frozen at commit `8d1698c9c04b06df3983e9acaf230a825145a50c`. Both builds ran on the same 324
templates in 251 repositories.

| | First round's build (`3536641f`) | Frozen build |
|---|---|---|
| **Compatible, weighted by repository** | 54.2% | **59.6%** |
| Compatible templates | 172 | 189 |
| The same with outside actions recorded, weighted | 98.6% | 98.2% |

The arm that carries out steps changed with the connectors: it now runs the steps for GitLab, Gitea, Argo CD and
Kubernetes, and refuses each step that the import refuses. An operator is taken to have given the connector access.

| What the import says | First round's build | Weighted | Frozen build | Weighted |
|---|---|---|---|---|
| Unchanged | 129 | 41.2% | 130 | 41.6% |
| An edit or a setting | 52 | 15.9% | 71 | 22.1% |
| Not supported | 139 | 41.5% | 118 | 34.5% |
| Ran and differed | 4 | 1.4% | 5 | 1.8% |

Templates that publish to GitLab or Gitea from a repository on GitHub need a setting, so they count in the second
row. The import read all 649 files and refused 4. Every manifest it wrote was valid. The form refused the answers
of 5.

## On the templates of the first round

These numbers steer the work and are no score, because the templates were used before.

| Working half, 413 templates | First round | Now |
|---|---|---|
| Compatible, weighted by repository | 43.4% | 53.3% |
| The same with outside actions recorded, weighted | 99.1% | 98.1% |

The second row fell for two reasons. Three templates register a file of Gitea with an address that Backstage
resolves to a missing file, so it shows no link to the catalog entry. Seikika resolves it to the file that was
published. The others read a file that this copy of the repositories did not have.

## The 6 that differed in the first round

| Template | Why |
|---|---|
| `8de3cff858f6` | Our fault: a warning of the YAML library stopped the run. Fixed |
| `667662c995dd` | The comparison lacked the source of a second repository |
| `fb449d0fcfca` | Backstage percent-encodes an expression that it does not render |
| `cf6530091f64` | Seikika gives an output link that Backstage leaves out |
| `5a5e8dbb91a1` | Seikika publishes a file that Git does not ignore either, and Backstage leaves it out |
| `1aab25999c29` | The link to a Bitbucket pull request is missing |

## The 5 that differed in the second round

| Template | Why |
|---|---|
| `0bd35a86eebf`, `d4f1ab95fb0b` | Our fault: `fs:delete` refused `.`, which names the whole workspace |
| `9743027e1697` | Our fault: `copyWithoutTemplating` ignored `.` |
| `1d1c7e9a1cf6` | Our fault: the address of a registered file on GitHub says `blob` where Backstage says `tree` |
| `d0ff5e70ef96` | Seikika finds the file of Gitea that Backstage misses, as above |

The four faults were fixed after the comparison. With the fixes, 323 of the 324 templates are the same with outside
actions recorded, 99.6% weighted by repository. That is a check of the fixes, not a score.

## What still blocks templates

No single gap is large any more. In the 118 fresh templates that are not supported, Harness pipelines block 13 in 10
repositories. AWS actions follow with 5 repositories, and Jenkins with 4. The rest are plugins' own and companies'
own actions, most of them in one or two repositories. An operator can map each to a workflow or a pipeline, or leave
it out. The tables do not credit that.

## Checks against real services

Two agents that had not written the code reviewed it, and found 20 faults. Each serious one has a test. The tests
run templates through the connectors against:

- GitLab CE 19.6.1, with a group access token. All of them pass with the Maintainer role, except that making
  someone the owner of a project needs the Owner role (`scripts/gitlab/templates.test.mjs`);
- Gitea 1.25, Argo CD 2.6 and a Kubernetes 1.34 API server without a node
  (`scripts/template-places/places.test.mjs`);
- a local GitHub, through GitHub's published API description (`scripts/github-emulate/scaffold.test.mjs`).

## What to doubt

- The first round's [doubts](./2026-12-27-public-backstage-templates-in-seikika.md#what-to-doubt) hold here too:
  generated answers, recorded outside actions, and public templates only.
- The recorded outputs of the steps for Argo CD and Kubernetes are empty in both arms, because the engine that they
  are compared with does not have those plugins. The tests above check what these steps do.
- Nothing ran on GitHub.com, GitLab.com or a managed cluster, and no application was synced.
