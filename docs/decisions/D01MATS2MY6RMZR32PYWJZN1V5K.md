---
id: D01MATS2MY6RMZR32PYWJZN1V5K
decided: 2026-12-27T03:35:00Z
---

# An operator's expressions take text apart, and a caller's do not

## Context and Problem Statement

This is operator work, top-down, about the box: the expressions in a manifest. It was decided in a coding session and
awaits the owner's review in the pull request.

**Problem.** Many Backstage annotations hold several values in one text: a list of Jenkins jobs, an instance in front
of a SonarQube key, an organization in front of a Sentry project. CEL's standard library has no `split`, so the tool
packages read one form of each annotation and showed nothing for the rest.

## Decision Outcome

**Decision.** Expressions in a manifest, and in the configuration of the `http` connector, have CEL's extended string
library: `split`, `join`, `replace`, `trim`, `substring` and `indexOf`. A `where` that a caller
sends to the API keeps the standard library.

The two differ in who writes them. An operator reviews a manifest. A caller can be anyone who may sign in, and
`replace` and `join` can make a text many times longer than what they are given.

## Considered Options

**Alternatives.** A `split` of our own would be one more dialect to document. Taking values apart in the `http`
connector would help one connector and no mapping or rule. A WASM function per package is much machinery for a comma.

## Confirmation

**Evidence.** The library is the one of the `cel` crate that Seikika already uses. It has the names of
[cel-go's](https://pkg.go.dev/github.com/google/cel-go/ext#Strings), without `lowerAscii`, `upperAscii` and `quote`. Tests run a manifest's expression with `split`
and refuse the same one from a caller. `scripts/tool-panels-acceptance.sh` reads eight annotations in their list and
instance forms.

**Reopen** when a manifest's expression makes a read slow, or when callers need to take text apart.
