# Review maintained source and examples

Review the changed behavior using the section for the file's language. For each
finding, cite the line, explain the behavior a caller would observe, and name a
change or test that would address it.

## Enforced by tools

Do not comment on findings already reported by the language checks. These
include Go formatting, external Dockerfile base image digests, invalid OpenFGA
models, Perl protocol conformance and the jq replay cases. Leave Python lint
and npm workspace lint and type diagnostics to their existing checks.

## Review criteria

- **Dockerfile.** Check that changes to the build context or stage boundaries
  still copy the intended runtime files and preserve the documented user,
  entrypoint and writable paths. Flag a new copy of build credentials or a
  change that silently drops a required binary.
- **Go.** Check that connector code propagates cancellation and errors to the
  caller and preserves the meaning of an empty result. Flag a request that
  loses its caller's context or presents a partial fetch as a complete one.
- **OpenFGA.** Trace who gains or loses a relation when a type, rule or
  inheritance path changes. Look for an existing or new case that exercises
  an allowed identity and an identity outside the intended scope.
- **Perl.** Check that new output keeps diagnostics on stderr, preserves
  command IDs across replies, and reports an upstream failure before
  completing the affected operation.
- **jq.** Check that transformations preserve project identity and revision
  and keep missing, stale and unexpected projects distinguishable from a pass.
  Ask for a replay case when a new branch changes the fleet verdict.
- **Python.** Check that subprocess failures, incomplete inputs and partial
  results reach the caller. Preserve the distinction between an empty valid
  result and a failed read. Flag a fallback that turns missing evidence into
  a passing result.
- **JavaScript and TypeScript.** Check that changes retain the documented
  interface and handle loading, rejection or cancellation where callers can
  observe them. Flag an asynchronous call whose error is lost or a late
  response that overwrites newer state.
- **Just.** Keep the fixture recipes and expected task-runner findings in sync.
  Require a matching expectation when a recipe changes a diagnostic the
  fixture demonstrates.
- **Make.** Check each recipe from the directory named by its invocation.
  Keep build outputs outside measured subjects. Require a failing command to
  propagate its exit status and keep the standalone checks usable without
  the portal workspace.
