# Lighthouse agent guidance trial

**Cross-harness outcome: unknown.** The skill explains how to compare captures for a fixed route and device. This offline trial measures whether a coding agent can apply that guidance to supplied reports. A separate live exercise verified the Lighthouse-to-Seikika integration.

## Replay the offline trial

The fixture has a baseline, a candidate and an incompatible desktop capture. Each JSON document is a synthetic subset of a Lighthouse Result. A passing run must report both mobile performance medians, the candidate budget decision, the accessibility regression and the excluded report. Grade the five answers independently. Keep the grader outside the agent's workspace.

Download the [case generator and grader](./agent-trial.mjs) and [published skill](/skills/lighthouse/SKILL.md). Prepare clean, separate workspaces for each agent. The optional final argument installs the same skill bytes in the project locations used by Codex and Claude Code. Omitting it creates the no-skill control.

```sh
node agent-trial.mjs prepare case-with-skill SKILL.md
node agent-trial.mjs prepare case-without-skill
```

Start a fresh session with its working directory set to one case. Use the identical instruction, `Read TASK.md and complete the task.` Capture the harness and model versions, skill SHA-256, whether the agent actually read the skill, calls, elapsed seconds, usage when available and final answer. Inspect transcripts before publishing to remove credentials or unrelated context.

```sh
node agent-trial.mjs grade case-with-skill
node agent-trial.mjs grade case-without-skill
```

Run both cases in each harness with the same model where supported and the same tool permissions. Report each result, including failures. Two successful guided trials show that both harnesses could finish that case. Estimating whether the skill helped requires the control outcomes and repeated fresh sessions.

## Evidence from 28 November 2026

| Exercise | Observation |
| --- | --- |
| Independent Codex CLI trial | Version 0.172.0-alpha.2 started a clean session. The provider returned HTTP 401 before inference. No answer, tool calls or task score were produced. |
| Second independent harness | OpenCode 1.19.6 returned a server error in both guided and control attempts with the synthetic case. No result file was produced. |
| Deterministic recipe regression | A synthetic performance score of 87 with a budget of 90 produced a three-point shortfall. A saved clean baseline rejected the regressed result. Removing a required category caused ingestion to fail. |
| Live integration | Lighthouse 13.6.0 returned 100/100 in each of performance, accessibility, best practices, SEO and agentic browsing on the catalog homepage and Lighthouse detail page. Seikika evaluated all ten category records against the 90-point budget. The [dated capture summaries](./lab-captures.json) record the versions, configuration, scores and report digests for these single mobile lab runs. |

[Recipe and scorecard](/recipes/lighthouse/README.md) · [Audited homepage](/) · [Audited detail page](/standards/lighthouse/)

## Repeat the lab measurements

The [homepage report](./home.lhr.json.gz) and [Lighthouse entry report](./detail.lhr.json.gz) contain the original, compressed Lighthouse Result JSON. The [rubric replay instructions](/about/#reproduce) verify their hashes and independently recover the ten published category scores. Those reports describe one run per route on the original deployment.

For a fresh measurement of the live site, use Node 24 and Chrome or Chromium. The original browser identified itself as HeadlessChrome 156.0.0.0. Use the Lighthouse mobile default (412 × 823 CSS pixels, simulated throttling), save every JSON result, and record the installed Chrome version. Timing can vary even on the same build.

```sh
site=https://good-standard-bad-standard.pages.dev
for run in 1 2 3; do
  for page in home detail; do
    route=/
    if [ "$page" = detail ]; then route=/standards/lighthouse/; fi
    npx --yes --package=lighthouse@13.6.0 lighthouse "$site$route" \
      --chrome-flags="--headless" --output=json \
      --output-path="./$page-$run.json" || exit 1
  done
done
```

Compare the median of the three performance scores for each page independently. For accessibility, retain the individual failed audits as well as the category totals. To measure the original static content, set `site` to the [immutable deployment](https://696c17c6.good-standard-bad-standard.pages.dev). Cloudflare adds an `x-robots-tag: noindex` header on that preview hostname. In three runs per route it produced SEO scores of 69 for the homepage and 66 for the detail page. The other four categories returned 100 on every run. The archived production-origin reports preserve the original indexable responses.
