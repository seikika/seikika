---
id: D01MAPQAEXD8QH27C5F1V53771M
decided: 2026-12-25T13:47:51Z
---

# A portal over local catalog files notices edits itself, and `init` writes it from the files

## Decision Outcome

**The git-files connector watches the local files it read and opens a full read when one changes. `seikika init --from-catalog`
writes a shared portal from a directory of checkouts, and asks for the two answers that decide access.** This is about
the box, the operator SDLC and the top-down end.

1. **Two rounds of [setup-ab](../../experiments/setup-ab-2/RESULTS.md) showed where setup effort goes.** In round 2, about six
   minutes of each Seikika run went to edits waiting for a two-minute `freshness`. Most other effort went to copying a
   manifest and a policy from the guide, then correcting the paths, the administrators' group and a person's ID.
2. **The connector compares files. It does not use the operating system's change events.** Each read notes the paths it looked at and
   their size and modification time. Between commands it looks at the same paths again, at most one fiftieth of the time, and
   waits for them to settle. So it covers new repositories, missing files and pattern searches. Change events
   often do not cross container mounts, need a watch per directory, and would add a dependency.
3. **The connector opens the read, so the portal keeps its own record of it.** The protocol already had `open`. The Rust SDK
   gained `Source::changed`, and connectors on stdio can now use it. Portals that do not offer `open` are not affected.
4. **`init` never picks who gets access.** `--org-from` names the repositories whose files may define groups, and `--admin` a
   person or group that those files define. Without them it lists what it found and writes nothing.
5. **Rejected: a shorter `freshness` in the guide.** It reads everything on a schedule when nothing changed, and still
   leaves a delay. GitHub reads keep `freshness`.
6. **Rejected: `init` trusts a repository when only one defines groups.** Whoever can write to that repository would decide
   team membership, and so access, without an operator having agreed to it.

## Confirmation

**Owner:** the maintainers of the git-files connector and of `seikika init`.

**Reopen when** looking at the noted paths costs a real portal noticeable input or output, an edit on some file system is
missed because size and time stay the same, or a third setup round shows that `init` does not lower the effort.

**Status:** ✅

**Where:** [watch.rs](../../crates/seikika-connector-git-files/src/watch.rs),
[catalog_files.rs](../../crates/seikika-cli/src/init/catalog_files.rs),
[connector-control.md](../design/connector-control.md), [the guide](../../npm/site/src/content/docs/operators/catalog-files.md)
