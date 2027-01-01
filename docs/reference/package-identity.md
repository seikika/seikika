# Package Identity Reference

**A package is identified by the names and contents of its files, through a pin in `seikika.lock`.** This
page is about the box (pinning). It specifies the pin and the lock, so that another tool can write or
check them. [D01MB4YR74ZENFKR5YQDYFASKR1](../decisions/D01MB4YR74ZENFKR5YQDYFASKR1.md) says why it looks like this.

## The pin

A pin is `v2:sha256:` followed by 64 lowercase hexadecimal digits. The digits are the SHA-256 of a
listing in UTF-8:

1. The first line is `seikika-package/v2`.
2. One line follows for each file: the SHA-256 of its content in lowercase hexadecimal, two spaces, and
   its path.
3. Lines are in ascending order of the path's bytes, and each line, also the last, ends with one line feed.

A path is relative to the package directory, uses `/` between its parts and has no `./` in front.
Contents are hashed as stored. Line endings are not converted.

This command prints the digits for the package in the current directory, with GNU tools:

```sh
{ echo seikika-package/v2
  find . -type f ! -path './.git/*' -printf '%P\n' | LC_ALL=C sort | xargs -d '\n' sha256sum
} | sha256sum
```

## What a package may hold

| In the package | Effect on the pin |
|---|---|
| Regular file | One line |
| `.git` in the package directory itself | Left out: it is Git's data when the package is a whole checkout. An OCI layer that holds `.git` is refused |
| `.git` anywhere below | The package has no pin |
| Symbolic link, device, socket or pipe | The package has no pin |
| A name that is not UTF-8, or has a control character or a backslash | The package has no pin |
| A file or directory that cannot be read | The package has no pin |
| Empty directory | None |
| Permissions, owner, times | None |

`seikika install` refuses a package without a pin and names the file.

**Permissions are left out on purpose.** An OCI pull and a Windows checkout do not keep the executable
bit, and one pin has to hold for every way to fetch a package. A package that runs a script it ships
must name the interpreter, as in `[python3, "${seikika:package}/adapter.py"]`.

**Files stay byte for byte as committed.** `seikika install` turns off Git's line ending conversion when
it clones. A `.gitattributes` file in the package's repository can still ask for one with `eol`.

## The lock

`seikika.lock` is JSON beside the portal's manifest. The [lock schema](../../crates/seikika-model/schema/lock.schema.json)
is compiled into the CLI.

| Field | Meaning |
|---|---|
| `format` | `seikika-lock/v1`. A reader that finds another format stops |
| `packages` | From each `include` spec, exactly as the manifest writes it, to its pin |
| `connectors` | From each released connector's package to the SHA-256 of its archive for each platform |

A package that the manifest names by directory has no entry. A pin that starts with anything but
`v2:sha256:` or 64 hexadecimal digits comes from a later version, and a reader stops.

## When a pin is checked

| Command | A package with a pin | A package without one |
|---|---|---|
| `seikika install` | Must match | Pinned as it is served now |
| `seikika install --frozen` | Must match | Refused |
| `SEIKIKA_PACKAGE_MIRROR` is set | Must match | Refused |
| Any command that loads the portal | Must match | Loaded from the cache |

The pin says that these are the files someone accepted. It does not say who published them: the first
install accepts what the origin serves. Review a new pin as you would any lockfile change.

## Old pins

Before this format, a pin was 64 hexadecimal digits without a prefix: the SHA-256 of each file's path, a
zero byte and its content, one after the other. Nothing marked where a content ended, so files could be
rearranged into another package with the same pin.

| Situation | What happens to an old pin |
|---|---|
| `seikika install` | Fetches the package again from its origin and compares it with the cached copy. If both match the old pin and are the same package, the lock gets a current pin |
| The two copies differ | Error. Someone rearranged one of them |
| The origin cannot be reached, or the package has no current pin | Warning. The old pin stays and is still checked |
| `SEIKIKA_PACKAGE_MIRROR` is set | Warning. A mirror may only serve what is pinned, so it cannot renew a pin |
| `seikika install --frozen` | Warning. The old pin is checked and the lock stays as it is |
| `seikika doctor` | Lists the package as `OLD PIN` |

An earlier CLI does not know current pins. It refuses the package and says that the content does not
match the lock. Upgrade the CLI everywhere before you commit a renewed lock.

A later release will refuse old pins with `--frozen`. Its release notes will say so.

## Changing this format

What a `v2` pin covers never changes. A rule that would give an existing package another pin needs a new
prefix, a reader for both, and a way to renew as above. Accepting something that has no pin today, such
as links, does not change an existing pin and can be added.

The [test vectors](../../crates/seikika-model/tests/package-pins.json) hold packages with their pins,
packages that shared an old pin, and names that are refused. Their digests were computed by a separate
implementation of this page.
