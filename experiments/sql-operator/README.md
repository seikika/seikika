# Can a fresh operator implement a release check?

The [DX benchmark protocol](../../docs/design/dx-benchmarks.md) defines
the comparison rules. See the [independent decision](RESULTS.md) for
observations and the frozen revision used for replay.

One authoring phase. Three independent GPT-6 sessions per arm. Each pair
uses one pinned fork's index paths. The SQL arm gets the installed CLI,
its README and a command source. The alternative uses Git and Node
directly. Both receive the source file, a sample policy, local help,
the table or input names and the read invocation. Neither gets a
solution. Operator setup of the source is outside the task.

Use fresh sessions with no conversation history. Send prompts/a.md through
prompts/f.md verbatim, in two waves of three. Set TASK.md to prompts/SQL.md
for a, d and e and prompts/Git.md otherwise. Use the catalog repos in
order for pairs ab, cd and ef. Restrict participants to their own directory
by instruction. The answer key is in this checkout and access is not
technically isolated. Disclose contamination or a material scaffold mismatch
and void the comparison. Only rerun after a documented infrastructure fault.

For each fresh DIR, from the frozen root on Linux with Node 24 and Git,
save the output of git ls-tree -rz --name-only SHA to TREE from the named
fork. Entries become empty index blobs without executing repository code.
Build with cargo build --locked -p seikika-cli --bin seikika. Omit the last
argument for Git. Review the submission before executing it.

```sh
node experiments/sql-operator/grade.mjs --prepare "$DIR" "$TREE" target/debug/seikika
cp experiments/sql-operator/prompts/SQL.md "$DIR/TASK.md"
# After the session, or copy its saved submission into DIR/check.mjs.
node experiments/sql-operator/grade.mjs --grade "$DIR" "$TREE"
```

An independent judge checks method compliance, grader evidence and this
threshold. SQL holds for this task if all three SQL submissions get all
six invocations right and at least as many full successes as Git.
Otherwise it fails. Score an absent submission as zero correct by supplying an empty check.mjs. Missing evidence is inconclusive. Publish all results,
including false passes, and min, median and max of cases correct, authored
lines and self-reported calls. No cost hypothesis, user preference, human
onboarding or speed inference. Token counts are unavailable. The narrow,
explicit task can saturate both arms.

The grader checks exact rows and exit status on a clean policy, denial,
absent and untracked paths, incomplete evidence, a missing policy file and recovery. The controls
drop missing rows, return success on incomplete input or implement the
full contract. Run node experiments/sql-operator/grade.mjs --controls.
