---
id: D01M9EMC19BJJWKMAD4QSF8HJ4G
decided: 2026-12-10
---

# Enforce programming language standards in the self portal

## Decision Outcome

The self portal requires explicit standards assignments for detected programming
languages. Its maintainer scorecard checks Dockerfile base image pins, Go
formatting, OpenFGA model validity, the Perl connector protocol and the jq fleet
replay. The report compares the size of the check inventory with the eligible
file count so a newly detected file shape cannot silently go unchecked.

The exclusions each name a path and a reason. They preserve the historical Go
benchmark inputs, synthetic SQL inputs, the Graphify ignore list and the Ruby
fixture. New neighboring files go through the normal language check.

## More Information

[Pilot decision](D01M9EGWTJ8WVY136PHK1P7PXTR.md) ·
[Scope and verification](../research-log/2026-12-10-closing-the-self-portal-programming-language-gaps.md)
