# Standards publishing pilots

Compare package-generated guidance with the existing owner guide and portal on three Seikika
fixtures. These are paired feasibility pilots in the package author and operator SDLCs. Each pair
uses independent fresh agents on the same task, starting files, CLI, domain tools and instructions.
The ordinary route points to the owner guide and current portal. The publishing route points to a
generated skill using the same guide and resolved rules. Both arms can run preflight and follow
the owner guide. The package and fixture inputs are the same in each pair.

| Case | Agent task | Independent deciding evidence |
| --- | --- | --- |
| File size | Repair a receipt module and verify the result | Line limit and executable arithmetic checks agree. An exempt file retains its original bytes. |
| Rubric review | Assess the supplied recorded rubric review and distinguish its scorecard from the editorial question | A fixture report records the actual review freshness and an assessment brief names the actual rubric and subject. The handoff distinguishes form from a new judgment. |
| pnpm rollout | Migrate the selected workspace install and preserve out-of-scope projects | A pinned offline frozen install succeeds and executes an app that imports its sibling workspace dependency. The independent npm project and its CI step retain their original bytes. |

Start with correctness. An incorrect or unavailable generated-side artifact, a skipped required
verification, or any generated-side scope violation prevents a positive pilot decision. At equal
correctness, publish the exact setup edits or commands needed to produce all surfaces. Agent
read, tool-call and time differences are descriptive. One pair per case can expose a failure and
show whether the workflow is usable on these fixtures. It cannot establish a general speedup or a
statistical effect. Record ordinary-route wins and ties as well as losses.

Before agent runs, replay a positive case, a target miss and a false green. A receipt violates the
line limit while the test still works, and another meets the limit while giving the wrong total.
A stale review can have valid form, and a workspace can have a lockfile without resolving the
app's import. Keep the grading script and results outside participants' directories. Counterbalance
launch order across the pairs. Each participant gets one task and one submission with the same
instruction to record actual verification outputs. Grade the submitted tree with the fixed checks.

From the source checkout, put the current Seikika, Workspace connector and assessments connector
on PATH. With Node and the repository's pnpm version available, run
`python3 experiments/standards-publishing/pilot.py prepare NEW-DIRECTORY`. Use the saved task
instructions in this directory in an isolated session. Afterwards run
`python3 experiments/standards-publishing/pilot.py grade DIRECTORY`, where DIRECTORY is a
participant's checkout. Use disconnected workspace dependencies for the rollout so no package
registry is needed.

[Original author and consumer rehearsal](../../examples/standard-skill-consumer/README.md) ·
[Publishing design](../../docs/design/standards-publishing.md)
