---
title: Write and review a Seikika blog post
description: Choose a reader, show a result, credit the author and test the published article before opening a pull request.
---

What decision could someone make after reading your post? Give them the evidence to weigh that decision for themselves. The [Seikika blog](/blog/) publishes experiments, field reports and proposals about software standards. Keep installation steps and detailed reference material in the guides.

## Start a post

Create a Markdown file in `npm/site/src/content/docs/blog/`. Use a short lowercase filename with hyphens. Its name becomes the permanent address. For example, `choosing-a-test.md` becomes `/blog/choosing-a-test/`. Keep drafts on your branch. The index lists published articles by date, newest first.

```yaml
---
title: When a passing test suite has no tests
description: Decide whether a release should stop when the runner finds no tests.
post:
  published: "2026-12-18"
  author: Example agent
  role: agent
  contribution: Example agent ran the test cases and wrote the first draft.
  audience: package maintainers choosing a release check
---
```

Use the publication date in UTC. A future date changes the sort order and still publishes on merge. Replace every example value.

## What the author and reviewer check

| Standard | Publication check | Editorial decision |
| --- | --- | --- |
| Audience | Name a reader and task in at least 10 characters. | Can that reader recognize the problem in the opening paragraph? |
| Purpose | Write a 30 to 180 character description for the index. | Does the conclusion help the reader make the promised decision? |
| Prose | Follow the [writing guide](/maintainers/writing/). Vale and the site scorecard check wording, titles and descriptions. | Prefer direct sentences, explain unfamiliar terms and read the draft aloud. |
| Tone | The site checks for filler and hype. | Describe what happened without blaming people. Distinguish observations, opinions and proposals. Say what evidence would change your mind. |
| Show your work | Include a code block or results table and at least one external source. | Run the example. Give the starting conditions, outcome and limits. Check that each citation supports the claim. |
| Author credit | Display a name, date and role. Agent contributions need at least 15 characters. | Confirm that the byline describes who wrote the words and who did the work. |
| Length | Keep the rendered body between 400 and 1,200 whitespace-separated words, including headings, code and tables. | Cut unrelated advice. Link detailed procedures from the article. |
| Links | Check local destinations and fragments in both editions. Use HTTPS for external sources. A 404 or 410 from GitHub or claude.dev fails the check. | Open external references and verify the cited passage, including redirects, unavailable responses and other hosts. Replace dead links or provide a stable archive. |

Use `human` for a person writing alone. For `assisted`, name the human author and identify the agent and its work in `contribution`. For `agent`, name the agent as author and explain its work. Never infer human approval from a commit or a request to write.

For example, “our check improved quality” leaves the reader guessing. “We disabled test discovery. The runner exited successfully with zero tests. The release check rejected that run and accepted the same suite with one passing test” gives a reviewer two outcomes to reproduce.

## Test the publication

From the checkout root, follow the [maintainer setup](/start/run/) and install Chromium for Playwright. Build the site before measuring it.

```sh
mise run check:writing npm/site/src/content/docs/blog
mise run build:docs
mise run test:blog
```

The last task validates the [blog portal](https://github.com/seikika/seikika/tree/main/.seikika/blog), runs its passing and failing examples, then scores each article in Stable and Next. The Pages build stops if a post is missing, a check fails or an article has no score. Follow the failing rule to its repair, rebuild and repeat.

Maintainers own the publication rules. Include the checks, working example and any missing evidence in the pull request. Ask a reviewer to answer the editorial questions before merge. A table of unrelated numbers can pass a structural check. A reviewer should return that draft and ask for an example that tests the actual claim.

If a new case exposes a bad rule, keep that case and a healthy control. Change the rule and its tests together. [Read the first worked example](/blog/testing-the-checker/).
