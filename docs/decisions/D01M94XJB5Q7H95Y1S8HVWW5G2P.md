---
id: D01M94XJB5Q7H95Y1S8HVWW5G2P
decided: 2026-12-06T05:34:59Z
---

# mise tasks run this repository's scripts, and Seikika scores task runners

## Decision Outcome

**This repository runs its checks and scripts through mise tasks**, declared in `mise.toml` next
to the tool pins (D90, D01M800DHD0Z1RTPH7CM46GZS3B). One task name is used by people, agents,
`AGENTS.md`, CI and the SDLC stage records.

1. **mise, because it already holds the pins.** Every contributor and CI job here installs tools
   with mise, and the repo portal starter already uses it to install `seikika`. Its tasks run with
   the pinned tools and environment, and it adds no new program, config format or install step.
   Task (go-task) is the runner-up: a built-in POSIX shell makes it the most portable for Windows,
   and it publishes a style guide. Its costs are a second binary and a second pin. just has no
   tool pinning, needs `sh` on Windows by default and is not accepting pull requests. The rest of
   the field each need a runtime this repository does not otherwise require (Nx, Mage, doit,
   devbox, Dagger), are build systems (Bazel, Buck2, Pants), are unmaintained (Earthly), or bring a
   second tool pinner (moon, pixi) ([task-runners.md](../design/task-runners.md) §3).
2. **pnpm scripts remain the npm workspace's own interface.** mise tasks call them, so pnpm still
   works without mise (take-it-out, D01M7ZRAJT47W11X5X3FEJ6QTX8). The same applies to
   `cargo` and to each script in `scripts/`.
3. **A task body is one portable command.** Shell syntax and logic go in a script under
   `scripts/`, so that the same body runs under `cmd`, PowerShell and `sh`.
4. **Seikika catalogs task runners as tools in the box.** A `task-runner` package carries a small
   adapter. It reads each runner's own JSON listing (mise, just, Task) and `package.json` scripts,
   and prints one NDJSON record per task in a shared shape, through the existing `ndjson` slot.
   The package scores those records against each runner's documented recommendations, with
   Seikika's own additions labelled as such
   ([task-runner-standards.md](../design/task-runner-standards.md)). Rejected: three new fittings in
   the runner connector. A fitting is a stopgap, and the slot needs no new Seikika code.
5. **The Seikika CLI is called from a task named after the SDLC stage it serves** (`seikika:validate`,
   `seikika:test`, `seikika:report` and the others in task-runner-standards.md §5). Each such task
   is one `seikika` argv with the portal path explicit, extra arguments forwarded and exit codes
   passed through. `seikika tasks config --for mise|just|task` prints those tasks, as
   `seikika tools config` prints pins. Seikika never runs the runner itself.

## Pros and Cons of the Options

Rejected:
- **Keeping root `package.json` scripts as the entry point.** They reach only the npm workspace
  and need Node for checks that are Rust, Python or shell.
- **A Seikika task runner, or `seikika run` for scripts.** That would make the box a factory (D45
  sprawl budget). `seikika run` stays the self-service actions command.
- **A Makefile.** It has no native Windows build and no machine-readable listing.

## More Information

Owning docs: [task-runners.md](../design/task-runners.md),
[task-runner-standards.md](../design/task-runner-standards.md),
[maintainer-sdlc.md](../design/maintainer-sdlc.md), [tool-installation.md](../design/tool-installation.md).
