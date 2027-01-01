---
id: D01MB4YR74ZENFKR5YQDYFASKR1
decided: 2026-12-31T02:27:03Z
---

# A package pin is a versioned digest of a file listing

## Context and Problem Statement

This is for operators and package authors, and about the box (pinning). It was made in a coding session
and awaits the owner's review.

**Problem.** [D89](D01M7WVNEYS0000000000000000.md) and [D01M9A9DSE75H37K5HM2RZZVMW4](D01M9A9DSE75H37K5HM2RZZVMW4.md)
rest on the content hash in `seikika.lock`: a moved tag or a dishonest mirror fails the install. The hash ran
each path, a zero byte and the content together, and nothing marked where a content ended. Whoever serves a
pinned package could move a fragment into the README before it, keep the hash, and so remove standards from
every portal that installs the package. Each of the 25 packages in this repository could lose all its
standards that way. If the reviewed package already held suitable bytes, a fragment could also be added.
The pin had no version, so no reader could tell a better one from a mismatch.

## Considered Options

| Option | Verdict |
|---|---|
| **A hash over a listing of file hashes and paths** (Go's `h1:` has this shape) | Chosen. `sha256sum` can reproduce it, and a listing can be read when two pins differ |
| Length-prefixed paths and contents | As safe, but nobody can check it without writing a program |
| The digest of the archive or the OCI layer | Differs for each way to publish, so a mirror could not serve a package pinned from Git |
| Git's tree id | SHA-1 in most repositories, and an OCI package has none |

| Question | Options | Choice |
|---|---|---|
| Permissions | In the pin, or left out | Left out. An OCI pull and Windows lose the executable bit, so one package would have several pins |
| Links | Follow, record or refuse | Refuse. OCI pulls refuse them already, and Windows stores them as text. They can be allowed later without changing a pin |
| Old pins | Refuse at once, or renew | Renew, with a warning where that is not possible. Refusing would stop every pipeline with a lock on the day it upgrades |

## Decision Outcome

**A package pin is `v2:sha256:<digest>`, where the digest covers a listing of each file's SHA-256 and path.
[Package identity](../reference/package-identity.md) is the specification. `seikika install` replaces an old pin
only after it fetched the package again from its origin and found the same package as in the cache.**

This replaces the hash in item 2 of D01M9A9DSE75H37K5HM2RZZVMW4. The rest of that decision stands, and
`seikika.lock` stays `seikika-lock/v1` from spec to pin.

## Consequences

- A package that holds a symbolic link can no longer be pinned for the first time. A portal that has an
  old pin for it gets a warning until links are removed or allowed.
- A CLI from before this change refuses a renewed lock, so a team upgrades the CLI first.
- Old pins stay as weak as they were until they are renewed. `--frozen` has to refuse them in a later
  release.
- A Windows machine that pinned a package with converted line endings gets a mismatch and has to pin it
  again. Such a lock did not work on other systems.

## Confirmation

`crates/seikika-model/tests/package_pins.rs` checks the vectors, and `crates/seikika-cli/tests/package_pins.rs`
checks moved tags and renewal with a Git host. [Guards](../../.seikika/guards/packages.yaml) names both.

**Reopen** when a package needs links or executable files, when SHA-256 is no longer enough, or when old
pins are to be refused.
