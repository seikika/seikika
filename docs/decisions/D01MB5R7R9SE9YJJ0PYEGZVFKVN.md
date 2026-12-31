---
id: D01MB5R7R9SE9YJJ0PYEGZVFKVN
decided: 2026-12-31T09:53:06Z
---

# Count the allocator apart from the rest in the scale gate

## Context and Problem Statement

The maintainers own this. It is about the box, and replaces one part of
[the decision that gates on instruction counts](D01M7Y0PQVZQXK8JKPM5584AF3F.md): that there are two counts.

Three sessions saw the gate fail on code they had not changed. mimalloc is C, so the machine's own C compiler builds it,
and it is about a fifth of the parallel count. For the same commit, gcc 13 gives 0.8% more parallel work than gcc 15,
and clang 18 gives 4% less. GitHub's machines have gcc 15, and cloud sessions have gcc 13. Main had also used 1.3 of the
2 percent since the baseline of 10 December.

## Considered Options

| Option | Why it lost or won |
|---|---|
| Count mimalloc's functions apart, with a wider tolerance | Chosen. The rest agrees within 0.1% for three compilers |
| Raise the tolerance to 3% | A real slowdown of 2% would pass on GitHub |
| Measure the base branch on the same machine each time | It needs a second build and run, and hides slow growth on main |
| Leave the allocator out | Code that allocates more would pass more easily |

## Decision Outcome

The gate counts three things: the serial path and the parallel work without the allocator, at 2% each, and mimalloc on
the worker threads, at 10%. That 10% is about as many instructions as 2% of all parallel work was.

The baseline is recorded again with GitHub's compiler, so the growth since 10 December is accepted.

## Consequences

- A local result now says the same as GitHub's, if the machine has gcc. With clang, `--ci` reports the allocator's count
  as an improvement that is not recorded.
- The serial count still contains the allocator's part of the main thread.

## Confirmation

`scripts/scale-gate.py` fails when one of the counts passes its tolerance, or when it finds no mimalloc function.
The [measurements](../research-log/2026-12-31-why-the-scale-gate-failed-on-unchanged-code.md) are in the research log.

Reopen this when the parallel count of one commit differs by more than 0.5% between two machines.
