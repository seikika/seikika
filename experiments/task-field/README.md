# Do task conventions help a static reader on unfamiliar source trees?

Register this procedure and [candidate order](pool.txt) first, then freeze the
actual sample, paths and hashes before running any arm. Reader and vocabulary
are unchanged at Seikika 843db14a. Previous work on [task runners](../../docs/design/task-runner-standards.md)
left wrappers and delegation unresolved. Defer reader changes through scoring.
This is an outcome study with no preference, causal, cost or execution claim.

## Selection

Take default branch heads at collection, in pool order. No reuse of the previous
30 or the cloud pilot repositories. Unfamiliar means held out from those trials.
Training familiarity is unknown. Use public open source trees with a root license,
a root package.json for JS or Cargo.toml for Rust, and a workflow run step.
Study source as data only. No upstream commands, dependencies, publishing source
copies or changes to upstream projects. Use the earlier [export filter](../gradual-discovery/fetch.py)
for regular text up to 1 MiB. Record failures, cap compressed archives at 50 MB
and extracted text at 100 MB per tree. Pin the first successful eligible export.

Score organization without consulting the tool vocabulary, predictions or labels.
Give one point per surface with a literal reference to ANY existing root task,
CI run steps and agent guide code (same files as the prompt). Match names in root
package scripts, mise tasks, Make, just, Task or Cargo aliases. Use a separate
shallow lexical pass, publish the witnesses and freeze its code before sampling.
Zero means detached, one means one surface wired, two means both wired. The
two references can be unrelated. This measures observable wiring, with no
judgment on general project quality. Take the first three per language in each
stratum, filling vacancies from the other language in pool order after exhaustion.
Stop early if all six quotas fill. Keep short strata and report imbalance.

## Arms and reference

Use one current revision per project. JS contributes types and lint and Rust
contributes clippy. Both callers are required. See the [frozen instructions](prompt.md).
Run the package twice with no bindings. Compare byte output. Project every
matching route onto the last task or direct for each caller, sorted and deduplicated.
Empty means no supported route. Keep crashes and missing outputs as failures,
never as correct empty lists. No promotion of unknown to a known negative.

Run three fresh shell agents and three fresh shell agents with those inventories.
Use the same model, tools, prompt, separate copies, full corpus and caps per run.
Within pairs launch shell first, assisted first, then shell first. No access to
history, external resources or answers. Shared machine, limits by instruction.
Keep answers, notes, call counts and timing when available. No code edits.
Record noncompliance, withhold a comparison if a required submission is missing
or invalid. Agent observations on the same trees are repeated readings.

An independent agent labels the same exported evidence blind to all arms, citing
paths and commands. Seal submissions and reference before grading. A separate
reviewer independently checks the labels, disputes, sampling, controls and scores.
Resolve supported corrections from source before final scoring, keep original
labels and publish sensitivity. Exclude a contested pair from all arms only if
unresolved and show its effect. Report shortcuts, errors and deviations.

## Decision rules

The [grader](grade.py) requires exact terminal sets for both callers. The primary
rate is exact pairs among pairs with at least one confirmed route. Show all-pair
exact counts, caller-specific route precision and recall, true and false shared
names and per-stratum totals. Empty denominators are unavailable. Report all
three runs and min, median and max. Summarize differences in percentage points.

- H1. Static active exact rate is at least 20 points higher for both surfaces
  than detached with at least four active pairs in each. If so, prioritize
  onboarding around named tasks. Otherwise investigate the missed constructs.
- H2. Static recovers at least 80 percent of real shared names with zero false
  shared names, given at least five real shared names. If so, trial shared
  suggestions. Otherwise keep review mandatory.
- H3. Median assisted active exact rate exceeds shell by at least 10 points
  without a higher median false route count. If so, test integration further.
  Otherwise withhold any recommendation for assistance.

Insufficient denominators are inconclusive. Failed controls or changed reader
void the affected test. Use the [controls](receipt.json) to check reversed order,
wrong terminal, invented routes, all empty, malformed, incomplete and duplicate
submissions. Run `python3 experiments/task-field/grade.py controls` to check
the receipt. Repositories are purposive, language and documentation may confound
strata, and this tests neither edits over time nor actual CI enforcement.
