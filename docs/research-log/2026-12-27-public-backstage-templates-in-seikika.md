---
date: 2026-12-27
---

# Public Backstage templates in Seikika

Of 402 public templates that a current Backstage scaffolder completes, 135 run in Seikika with no change
and no setting to fill in. Another 82 need an edit or a setting. 179 need something that Seikika does not
support, most often publishing to GitLab or a plugin's own action. Six ran and gave a different result.

The metric was registered before the runner had a score, in
[the experiment](../../experiments/backstage-templates/README.md). This half of the templates was kept
back and compared once, at commit `3536641febf641f98e44c1456d721746dc098fd7`.

## The registered metric

A template counts only when everything is equal: step order and status, every file in the workspace, every
request to GitHub, and the output. An unsupported step counts against it. Each repository weighs one.

| | Working half | Kept-back half |
|---|---|---|
| Repositories | 269 | 263 |
| Templates that Backstage completes | 413 | 402 |
| **Primary: compatible, weighted by repository** | 43.4% | **46.3%** |
| Compatible templates | 173 | 177 |
| Cases that ran and differed | 2 of 786 | 2 of 771 |

The primary metric gives no credit for an operator's setting, so a template with an `http:backstage:request` step
fails it even when the guide's one line would make it run.

## Work it takes

`seikika template import` sorts each template, and `support.mjs` joins that with the comparison. *Weighted* is the
mean over repositories.

| Result | Working half | Weighted | Kept-back half | Weighted |
|---|---|---|---|---|
| Unchanged | 124 | 32.0% | 135 | 35.1% |
| An edit or a setting | 84 | 19.4% | 82 | 19.4% |
| Not supported | 202 | 47.6% | 179 | 43.9% |
| Ran and differed | 3 | 0.9% | 6 | 1.6% |

The import read 720 and 741 template files. It refused two in the kept-back half, and every manifest it wrote was valid.
No form refused the answers that the comparison used.

## Is it the engine or the missing actions?

With every outside action recorded as Backstage's arm records it, 99.1% of the working half and 98.4% of the
kept-back half are the same, weighted by repository. That is 410 of 413 and 396 of 402 templates.
Expressions, filters, conditions, loops, skeletons and outputs are therefore close to equal, and the gap is
in the actions.

What blocks templates in the working half, by the number of repositories it touches. *Alone* means that nothing
else blocks them.

| Step | Repositories | Alone |
|---|---|---|
| `publish:gitlab` and its merge request | 39 | 22 |
| `argocd:create-resources` | 24 | 9 |
| `publish:gitea` | 14 | 5 |
| Witboost's GitLab actions | 12 | not counted |
| Harness actions | 9 | not counted |
| Ansible actions | 9 | 4 |
| `publish:azure` | 8 | 3 |
| `fetch:cookiecutter` | 5 | 4 |

A portal can map an Argo CD, Harness or Ansible step to a GitHub Actions workflow, or leave it out. The count
above does not credit that.

## Seikika accepts templates that Backstage refuses

Current Backstage fails a run when an action gets an input it does not declare. Many public templates do that,
often with `allowedHosts` on `publish:github`. Seikika warns and goes on. In the kept-back half it completes 374
of 655 cases that Backstage does not. This is a difference, and it is not counted as compatibility.

UNKNOWN_READING

## What to doubt

- One kept-back case was seen by accident before the comparison: template `0158ca488c12` of
  `thschue/backstage-templates`, with its minimal inputs. Without that repository the primary metric is 46.1%.
- Two edits came after the frozen commit: a method was renamed, and the connector got guards for branches of
  pull requests. The comparison used the frozen build.
- The Backstage arm is Backstage's own engine and workspace actions. What reaches outside is recorded, so
  nothing here shows a result on GitHub.com.
- Both arms ran with generated answers. A custom form field returned a value of its declared type.
- The comparison does not apply the GitHub connector's limit of 1000 files and 20 MiB for one run. No template
  that counts as compatible ended with more than that.
- The supporting reading that allows undeclared inputs was started again in the kept-back half, because the
  machine ran out of memory. The primary run finished the first time.
- Code search finds public templates. Private ones may use other actions.

## Checks of the product itself

`examples/backstage-templates/acceptance.mjs --browser` imports a template, serves the portal, fills in the form,
confirms the preview and finds the repository in the catalog, against a local GitHub. It found three faults that
the comparison could not: the server refused the preview's operation names, a run never matched its
confirmed preview because of a new random seed, and the run ended before the catalog listed the repository.
`scripts/github-emulate` checks requests against GitHub's published API description and messages against the
connector schema.
