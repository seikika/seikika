# Shell script standard

The package puts ShellCheck and shfmt results in Seikika's runner and ratchet. The
tools also run independently. Bats runs directly in CI so contributors see which
behavior test failed.

| Requirement | Command |
| --- | --- |
| ShellCheck 0.11.0, zero warnings and errors | `shellcheck --severity=warning -- path/to/script.sh` |
| shfmt 3.12.0, two spaces and indented case arms | `shfmt -i 2 -ci -d -- path/to/script.sh` |
| Bats 1.12.0, shell behavior tests | `bats tests/shell` |

Declare the intended shell with a shebang or a ShellCheck shell directive. Quote
expansions and preserve argument boundaries. Handle expected failures explicitly.
Keep ShellCheck suppressions narrow and explain why they are safe where they apply.

Add a Bats case for a bug fix or externally observable change when it can be
exercised in isolation. Cover the expected output or side effect and exit status.
Use Bats temporary directories and stub external commands as needed. Keep
credentials, network calls, and shared resources out of these tests. Format
`.bats` files with shfmt before running them.

## Use it

Choose a Git commit or release containing this directory and include the
package. Seikika runs its adapter from the pinned package, so there is nothing to
copy. The adapter needs `python3` and `git` on PATH. It checks the tracked and
unignored untracked files that match `files`, Git pathspecs relative to the
checkout root, and every `.sh` file when `files` is unset. List extensionless
shell launchers explicitly where a pathspec would otherwise miss them.

```yaml
include:
  - package: github:seikika/seikika/packages/shell@<ref>
    with:
      files: ["scripts/*.sh", bin/launcher]
```

From the checkout root, run `seikika install .seikika`, install the pinned tools
from their upstream releases or use `seikika tools config .seikika --for mise`
to generate pins for your mise configuration. With the tools on PATH, run `seikika doctor .seikika` and `seikika report .seikika --all`. The report
should show one `ShellScript` per selected source, with rules for lint and
formatting. Set `name` and `kind` to distinct values for multiple includes. Use
`track` and `owner` to place the scorecard in your portal.

In [CI](https://seikika.com/operators/ci/), require the portal ratchet and add a
step that runs `shfmt -i 2 -ci -d tests/shell/*.bats` and `bats tests/shell` from
the checkout root. Set the path to your Bats suite. Seikika uses these same checks
in its [maintainer workflow](../../.github/workflows/ci.yml).

## Limits and compatibility

- When no pathspec matches a file, the run fails instead of reporting nothing.
  A pathspec that matches nothing next to one that does is ignored, so check
  that the report lists each script you expect. The tools' findings are as
  ShellCheck and shfmt report them at the pinned versions.
- While the deprecated `command` is set, `files` is ignored.
- The public surface is the parameters, the `ShellScript` fields, and the
  `shellcheck-clean` and `shfmt-clean` rules. A renamed parameter keeps working,
  marked `deprecated:` with its replacement, until the next major version.
  `command`, which named the adapter's path, is deprecated in favour of `files`:
  the pathspecs after `check-shell.py` in it are still checked.
- It needs a Seikika that substitutes the package directory token in fragments.

## Verify changes to the package

Run `seikika validate packages/shell/tests` and `seikika test packages/shell/tests`
to check the package rules against fixtures. Run `bats tests/shell` in Seikika's
checkout to exercise the adapter with the pinned tools and test the launcher.

## Sources

- [ShellCheck CLI and diagnostics](https://github.com/koalaman/shellcheck)
- [shfmt and shell dialects](https://github.com/mvdan/sh)
- [Bats test authoring](https://bats-core.readthedocs.io/en/stable/writing-tests.html)
