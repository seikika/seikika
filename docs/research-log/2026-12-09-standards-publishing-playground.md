---
date: 2026-12-09
pr: 583
---

# Standards publishing playground

The playground shows one editable standard as a human preview, an Agent Skill, and an Open Code Review checklist. It uses the production Rust compiler and scoring pipeline. The browser replays a fixed line-count record from the example. [Compiler rollout design](../design/compiled-skill-rollout.md) · [Worked example](../../examples/standards-playground/README.md)

## Artboard

An independent agent reviewed three rendered designs over local HTTP in Chromium at 1440 and 390 pixels. The agent scored each dimension from 0 to 4.

| Proposal | Trace a rule | Edit and recover | Read on a phone | Fit the worked example | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| Side-by-side source and output | 4 | 3 | 3 | 4 | 14 |
| Guided lesson | 2 | 3 | 4 | 3 | 12 |
| Three columns of outputs | 4 | 2 | 2 | 3 | 11 |

The side-by-side layout keeps the source next to a full published file. It stacks on a phone. The first instruction borrows the guided lesson’s small edit, and the flow diagram shows the three publishing destinations without compressing the generated files into narrow columns.

## Reproduction

On Linux with Node 24.22.3, Rust 1.97 and Seikika 0.8.0, the docs build compiled the engine for `wasm32-unknown-unknown`. From the checkout root, `node npm/site/scripts/standards-data.mjs --check-native` matched both generated files byte for byte against the CLI. The published Seikika 0.8.0 archive also produced identical bytes. The same build check exercised changed thresholds and guide text, plus malformed YAML, malformed recipe JSON, and a missing guide heading.

A disposable copy of the example passed manifest validation, emitted both Markdown files, and printed its human reference with `seikika report seikika.yaml -o standard`. The native fixture check exited 1 at two lines and 0 at three. Comparing the previously installed skill exited 1 after the threshold edit. Open Code Review 1.14.9 resolved the compiled checklist for `src/receipt.py`. The arithmetic test passed, then failed after addition was replaced with subtraction.

A fresh agent followed only the built HTTP site at 1440 and 390 pixels. The agent edited the rule, compiled with the keyboard, inspected and downloaded both artifacts, broke a guide heading, and reset the example. The WASM response was successful and the pages fit both widths. The review led to moving the rule into the initial editor viewport and distinguishing the playground filename from the file-size package walkthrough. The browser review covers a fixture and keyboard use. It provides no evidence about how a deployed coding agent follows the downloaded skill.

The Stable and Next builds completed. At 390 pixels, a reader followed each guide to the correct playground. Each playground fetched its own WebAssembly asset over HTTP and recompiled the changed threshold. The complete Chromium simulator suite also passed.
