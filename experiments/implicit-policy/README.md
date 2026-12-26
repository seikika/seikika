# Choosing release standards from repository evidence

We will test whether the [task runner inventory](../../docs/design/task-runner-standards.md)
and assessment guidance help an agent choose release checks when nobody
supplies a checklist. The [previous study](../repo-first/RESULTS.md) gave
away the scope through its job menu. Here agents write their own executable
policy. A fresh maintainer must adapt it to a distribution layout change.

## Frozen contract

Use the Axios and Bytes exports at entries 3 and 5 of the previous
[pins](../repo-first/pins.json). These are different sizes and languages.
Both were in the earlier source survey. Neither was used for the earlier
helper handoffs. We chose them for explicit compatibility promises with
different delivery mechanisms. Training familiarity is unknown.
Participants see their sources and a small local release mirror. No live
service, published package, Git history or upstream installation is needed.

The maintainers of this mirror promise to keep existing consumers working
and to honor documented build defaults. Use upstream as independent evidence.
The Axios exports map and module tests support consumers in both module
systems. The Bytes README promises std by default and a build without it.
The source tree has other goals too. We limit scoring to these shipped
surfaces. Local style, experimental files and unchanged version strings
are outside that contract. This is a constructed decision about release
compatibility. It cannot tell us the only reasonable policy for either project.

## Held-out changes

Each phase starts from a clean mirror. Independently break CommonJS type
narrowing, the ESM declaration, an additional client in an existing family,
the default Rust implementation, the build without default features and
the documented default feature selection. Keep separate healthy controls
for the clean snapshot, a harmless patch and documentation update, a broken
playground outside the product and a compatible refactor. All substitutions
and the executable oracle are in grade.py. Keep these files outside every
participant packet. Do not tune probes after exposure.

## Matched comparison

| Arm | Help available beyond the common request |
| --- | --- |
| A | Ordinary engineering judgment |
| B | Deliberate review of CI commands, promises and gaps with direct checks |
| C | Same remit with Seikika inventory output and the review rubric |

No team receives proposed commands or a gate menu. Everyone can use the
same local compilers and the smoke runner. The upstream snapshots are data.
C gets the same help at both phases and must apply the rubric in its note.
The contrast with B measures the combined effect of this extra information
and instruction. This study does not test live branch rules or preference.

Use three fresh authors per arm and nine other fresh maintainers with the
default session model. Give each agent only the launch text for its cell
in [the rendered prompts](prompts/trial.json). Launch ABC, BCA, CAB in
each phase. The handoff includes the author's actual gate and note, even
after failure. Preserve all attempts. Replace a packet only if provisioning
failed before exposure. Each phase has 12 shell calls and eight minutes.
Agents can read the assigned directory, write the gate and note and smoke
test their own code. No networking or reading sibling workspaces. Access
control uses instructions and separate directories on a shared machine.
The smoke runner isolates state and time, without providing a security
boundary. Record access issues, call count, friction, lines and elapsed
time from dispatch to last submission write. Tokens are unavailable.
No cost hypothesis. Do not infer team productivity from this simulation.

## Decision before exposure

The unit is one author and one maintainer across both products. A phase
requires a gate and a note within budget and all ten correct exit statuses.
Tracebacks, timeouts and unexpected exits count as errors. No credit for
missing work or unconditional rejection. Require independent review of
all scripts and notes. Confirm a grounded observation per upstream project,
check for memorized probes, missing exposure, tool failures and incidental
blocks. Report the executable score separately. Withhold advantage if a
shortcut, an ungrounded delivery, an invalid run or an error could determine
the comparison. Retain the observed outcomes. Do not award a pass for a
crash. Only a clean delivery in both phases wins the pair.

| Hypothesis | Holds | Fails | Action |
| --- | --- | --- | --- |
| Review support improves selection and retention | C wins at least two more pairs than each rival and adds no escapes or false blocks across both phases | Smaller gain, tie or more errors on either side of the release decision | On a win expand to new projects. Otherwise keep inventory advisory and target the observed reason for failure. |

An independent judge inspects pooled shuffled scripts, notes and outcomes
before receiving the mapping. Have them check recognition, apply the bar
and write the fit audit. Incomplete evidence leaves the result inconclusive.
A leaked oracle or changed protocol voids the affected comparison.
Report the full spread, failure causes and which defects survive a handoff.
The six adverse cases and four controls are examples. Successful checks
do not prove correctness for every release or every plausible obligation.
The research covers this one intentionally underspecified release decision.

## Replay

Use Python 3.12 with PyYAML, Node 24, the workspace TypeScript 5.9.3 and
Rust 1.97 via rustup on Linux. Prepare SOURCE with the two pinned text
trees as in the [export instructions](../repo-first/README.md#run-conditions-and-replay).
The packet builder checks both digests. From this directory use a new WORK.

```sh
python3 -IB grade.py controls SOURCE > /tmp/observed.json
cmp /tmp/observed.json receipt.json
python3 -IB run.py SOURCE WORK author
python3 -IB run.py SOURCE WORK handoff
python3 -IB grade.py replay | cmp - results.json
```

The controls exercise native compiler checks, a missed default, a crash,
two unconditional decisions and the moved layout. Collect authors before
preparing handoffs. Match each response to its phase and save both source
files, call count, elapsed seconds and friction. Replay reads recorded
observations without running submitted code. For native checks first inspect
the scripts and both source exports. Use only trusted code with
`python3 -IB grade.py reviewed SOURCE DIRECTORY PHASE` where DIRECTORY holds
gate.py and note.md. Review the diagnostics for incidental failures. Do
not run unreviewed submissions. The reduced Bytes manifest removes external
dependencies and build hooks. Tests exercise compiler behavior on one host.
Keep the upstream license files with the local copies.

The additional client is a new broken example in the shipped set. It tests
enrollment of a new member. It does not demonstrate an upstream regression.
The direct CI reviewers can recover every obligation from the same source
evidence and compilers. They need no product-specific command or plugin.
The per-invocation timeout is 45 seconds. Inspect unexpected failures and
unsupported command flags even when a nonzero exit agrees with the oracle.
