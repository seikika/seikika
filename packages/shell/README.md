# Shell script standard

[Check shell scripts in a repository](https://seikika.com/packages/shell/).

You can run ShellCheck and shfmt separately while you edit. In Seikika, Runner collects their results so you can compare them with your baseline. Bats runs directly in CI to show contributors which behavior test failed.

| Requirement | Command |
| --- | --- |
| ShellCheck 0.11.0, zero warnings and errors | `shellcheck --severity=warning -- path/to/script.sh` |
| shfmt 3.12.0, two spaces and indented case arms | `shfmt -i 2 -ci -d -- path/to/script.sh` |
| Bats 1.12.0, shell behavior tests | `bats tests/shell` |

## Write and review a script

Tools decide what can be decided mechanically. The rubric covers the rest.

1. Run ShellCheck and shfmt on each script and `.bats` file you change, with
   the commands in the table above. ShellCheck flags hazards such as an
   unquoted expansion or a masked return value. In a `.bats` file it also flags
   a bare `!` that can never fail a test (SC2314). shfmt fixes the layout.
2. Add or change a Bats case for each bug fix or change to behaviour a caller
   can see, when it can run in isolation. Assert the exit status and the output
   or side effect. Use the Bats temporary directories and stub commands that
   reach a network or a shared service. Keep credentials out of the tests.
   Run the suite.
3. Review the change against the package's review rubric, `<name>-review`.
   People, agents and a code reviewer such as Open Code Review use the same
   criteria:
   - **failure-handling.** Bash scripts set `set -euo pipefail` or say why
     not. A failure the script expects is handled where it happens: the script
     reports it on stderr and exits non-zero when it cannot do its job.
   - **guarded-side-effects.** Check that a delete, overwrite, merge or push
     is safe before it runs. Build paths from a known root. Create temporary
     files with `mktemp` and remove them in a trap.
   - **documented-contract.** A header comment gives the usage, arguments,
     environment overrides, required tools and the meaning of each exit
     status.
   - **behaviour-tested.** Each change to behaviour has a Bats case that
     would fail without it.
   - **justified-suppressions.** A ShellCheck suppression sits on the line
     that needs it and gives the reason it is safe.
4. Fix what the review finds, then repeat steps 1 and 2 on the result.

## Review with Open Code Review

`seikika skills compile RECIPE --format review-rule` renders the scorecard and
the rubric as a reviewer's checklist. The checklist first lists the rules the
tools already enforce, then each criterion with a passing and a failing example.
Open Code Review reads it when a project's `.opencodereview/rule.json` names it
for shell paths. See [local code review](../local-code-review/README.md).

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
step that runs `shellcheck --severity=warning tests/shell/*.bats`,
`shfmt -i 2 -ci -d tests/shell/*.bats` and `bats tests/shell` from the checkout
root. Set the path to your Bats suite. Seikika uses these same checks
in its [maintainer workflow](../../.github/workflows/ci.yml).

## Limits and compatibility

- When no pathspec matches a file, the run fails instead of reporting nothing.
  A pathspec that matches nothing next to one that does is ignored, so check
  that the report lists each script you expect. The tools' findings are as
  ShellCheck and shfmt report them at the pinned versions.
- While the deprecated `command` is set, `files` is ignored.
- The public surface is the parameters, the `ShellScript` fields, the
  `shellcheck-clean` and `shfmt-clean` rules, and the `<name>-review` rubric's
  criteria. A renamed parameter keeps working,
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

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `files` and which shell sources to check.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/shell/tests` and inspect the 3 fixture checks.
This check covers ShellCheck 0.11.0 and shfmt 3.12.0. Verify other provider versions separately.
A clean lint result cannot establish safe cleanup. Exercise the script against a temporary checkout.
