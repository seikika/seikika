---
date: 2026-11-27
pr: 152
commit: 1ff94d02f8
---

# Shell script standard

- Used the pinned ShellCheck, shfmt, and Bats binaries to exercise the adapter
  and run five isolated Bats regression cases. The package portal passed three
  fixture assertions and the maintainer portal passed 145.
- A temporary consumer portal using Seikika 0.2.1 accepted a clean script. After
  injecting SC2155 and an indentation defect, its strict ratchet exited 1 and
  named both failed rules. [Shell standard](../../packages/shell/README.md)
