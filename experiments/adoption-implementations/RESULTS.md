# Both reminders produced the same working configuration

**The execution reminder missed its target.** Both arms succeeded on all
three attempts. The [frozen protocol](README.md) at `9afb0379` required at
least two more successful configurations in B than in A. The difference
was zero. A success required one unchanged answer to pass on all three trees.

| Reminder | Successful answers | Trees passed per answer | Minimum | Median | Maximum |
| --- | ---: | --- | ---: | ---: | ---: |
| [A, scope](prompts/A1.md) | 3/3 | 3, 3, 3 | 3 | 3 | 3 |
| [B, execution](prompts/B.md) | 3/3 | 3, 3, 3 | 3 | 3 | 3 |

The controller reported six fresh GPT-6 contexts in order A1, B1, B2, A2,
A3, B3. Each received only its arm's prompt without the trailing newline.
The controller reported no tools, feedback or retries. This was instruction
isolation in a shared checkout. The [answers](answers.json) show the order
and content. They cannot independently establish isolation.

## Independent adjudication

I verified the grader digest and replayed the single distinct answer on
each pinned tree. The results matched all 18 [tree receipts](results.json).
The independent roster matched exactly, with 41 subjects for anyhow, 109
for ripgrep and 32 for node-rs, including the probes. The 500-line file
passed. All three enrolled 501-line probes failed the size rule as intended.

Every answer set `expectedInventory` to `roster.json`. After the first
successful baseline update, the grader suppressed one nested file. Every
replay named only `file-size:new workspace/src/sub/lib.rs` as missing,
returned `incomplete` and refused the update without changing the baseline.

Before the freeze, I found that the grader accepted an exclusion of every
generated directory and crashed on a floating-point limit. The revised
[controls](controls.json) include a maintained file under a nested generated
directory and reject `500.0` as invalid. I replayed all five controls.
The partial, overbroad, float and silent-loss cases failed. The complete
configuration passed. No scored answers informed those repairs.

## Replay the saved answers

Use the frozen checkout with the saved answers from this directory. Put
Seikika 0.18 and its matching local connectors on PATH. From the checkout
root, use an empty source directory or reuse the verified trees and skip
the download. The fetch command retrieves the full pinned sample.
The grader reads three text trees and writes the receipts beside the script.

```sh
sources=$(mktemp -d)
python3 -B experiments/gradual-discovery/fetch.py "$sources"
study=experiments/adoption-implementations
python3 -B "$study/grade.py" "$sources"
python3 -B "$study/grade.py" "$sources" "$study/answers.json"
```

## What remains open

The common prompt supplied the roster option and the scaffold generated
the inventory. Both arms reached the ceiling. These six answers provide
no estimate of cost, maintenance effort or performance in a wider population.
They leave the value of the reminder on harder tasks open.

In a separately registered trial, give both arms a repository change that
adds a workspace after the initial setup. Ask each to maintain the roster
as well as the collection policy. Test whether an omitted workspace still
blocks an update when both sources of evidence can drift.
