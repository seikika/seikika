---
date: 2026-12-05
---

# Inspection programs: industrial practice and tiered model judgement

- Two research passes for [design/inspection-programs.md](../design/inspection-programs.md), one on
  how plants, nuclear operations, aviation maintenance and NDT tier expert human time, one on
  cascades, LLM judges, model pricing, eval frameworks and agentic CI. Each claim in the appendices
  is labelled verified, secondary or unverified.
- Blocked or unreachable: nerc.com and standards.doe.gov (full text), github.github.com (gh-aw docs),
  inspect.aisi.org.uk, developers.openai.com, ai.google.dev, and the GitHub API for star counts.
  Workarounds: regulator PDFs on nrc.gov and law.cornell.edu, standards previews on
  webstore.ansi.org, Inspect's docs source and repository LICENSE files on GitHub. Most normative
  standard text (ISA, ISO, AIAG, API, SAE, ASNT) is paywalled and was read through previews and
  secondary summaries.
- Counted verdicts in `.seikika/assessments/` with a short script: 134 files, 596 verdicts, 374
  pass, 192 fail, 30 unsure; every assessment that names a model names a frontier-class one. No
  model was run and no benchmark was registered; §6 of the design is a proposal for one.
- Two independent reviewers then checked the proposal, one for evidence and alternatives, one for
  fit with Seikika as built. They recounted §2.3 (it matched, with two listing errors), re-verified
  the vendor cost guidance and Inspect's `cascade()` against their sources, found the PPI
  illustration and worked example arithmetically wrong, and found that the draft overlooked
  D01M8XJEK8YFTC5R51AKQA6P33X and the existing `assess check --queue`. The design's §8 records every
  finding and its disposition. The evidence reviewer couldn't reach arxiv.org, langfuse.com or
  sqconline.com, so the prior art it added is from search excerpts and labelled as such.
