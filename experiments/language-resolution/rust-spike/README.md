# E5: the policy-only resolver in Rust, cold

**Question.** Can a policy-only preflight answer within E4's budget, p50 ≤ 300 ms per call as a
fresh process in a release build, if Linguist's rules are compiled into the binary instead of
parsed at start? The Python prototype (`../resolve.py`) took 539 ms cold, most of it loading.

**Layer and scope.** Maintainer SDLC, operator surface (preflight). This is about the **box**:
carrying a language registry, attaching units, remembering the baseline. No tool changes.
Nothing here is decided. It tests a proposal that would extend [D01M92F2SKX621PH8DS7DBGBWTM](../../../docs/decisions/D01M92F2SKX621PH8DS7DBGBWTM.md) and
[D01M966B03WA8JCCJAVN84VF4HD](../../../docs/decisions/D01M966B03WA8JCCJAVN84VF4HD.md) and change
[reserved-kinds.md](../../../docs/design/reserved-kinds.md) §2.1; see [the parent README](../README.md).

## Conclusion

**Pass, with about 10× headroom.** On the 32-file sample, a fresh release process answers in
**29.7 ms p50 / 31.9 ms p95** reading every manifest (`--units full`), and **15.2 ms p50 /
16.8 ms p95** reading only the manifests that could own the path (`--units ancestors`). Every
call of 3 rounds × 32 files × 2 strategies stayed under 300 ms (one 78 ms outlier in `full`).
The Python prototype took 511 ms p50 cold on the same machine and checkout.

**Parity: 32 of 32 answers identical** to the Python prototype run on the same checkout, field
by field, and `ancestors` gives the same answer as `full` for all 32. Against the committed E4
answers (`../results/e4-answers.json`) the only difference is `baseline.committed`: the
baseline was recommitted (435ebb8) after E4 ran.

Compiling the registry in removes the cost that dominated Python: loading it takes 0.4 ms. What
remains is reading manifests and spawning git, so a full implementation need not cache anything
to meet the budget, and the ancestor-only discovery halves the time again.

## Phases (p50 ms, fresh process, 96 calls each)

| Phase | `full` | `ancestors` | What it does |
|---|---:|---:|---|
| registry | 0.43 | 0.43 | parse `profiles.yaml`, add its registry languages; Linguist's tables are static |
| units | 18.51 | 4.18 | `git ls-files` (2.6 ms alone), keep regular files, read and parse manifests; `ancestors` passes only the candidate manifests as pathspecs |
| baseline | 4.19 | 4.10 | parse `.seikika/results.json` (421 KB) and `git log -1` for its commit date (2.0 ms) |
| resolve | 3.84 | 3.65 | `git check-attr` (2.3 ms alone), read and classify the file, match profiles, assemble |
| total in process | 27.22 | 12.73 | wall time adds about 2.5 ms of process start |

A bare `git` spawn costs about 1.6 ms here, so the three git calls are about half of the
`ancestors` total. Parsing `.gitattributes` in process instead of `git check-attr` would save
about 2 ms; it was not needed for the budget. On PostHog (22,730 tracked files) `git ls-files`
alone takes 19.6 ms, which favours `ancestors` for large repositories.

## Method

- `build.rs` reads Linguist v9.8.1's `languages.yml`, `heuristics.yml`, `vendor.yml` and
  `documentation.yml` from `LINGUIST_DIR` and writes sorted tables (869 languages; 1,520
  extensions, 439 filenames, 169 interpreters, 1,334 aliases) and 152 disambiguations over 430
  distinct heuristic patterns. Patterns are translated as `ruby_re` does (`(?m)` for Ruby's
  line anchors, Ruby `m` → `s`, `\h` → hex class), test-compiled at build time (0 fail), and
  compiled at run time only when a file reaches them. Unlike Python, the `regex` crate accepts
  Ruby's `(?-m)` (translated to `(?-s)`) and mid-pattern `(?i)`, so 4 patterns the prototype
  rejects work here; none of them is reached by the sample. The heuristics use no lookaround
  or backreferences, so `regex` suffices.
- `src/linguist.rs`, `src/units.rs` and `src/main.rs` port `linguist.py`'s `classify`,
  `units.py`'s discovery and `owners`, and `resolve.py`'s `Context` and `resolve`. Workspace
  membership (`member`) and the vendored and documentation flags are not computed: no answer
  field uses them. The port covers the keys S4S's `profiles.yaml` uses, not the additions E6
  made for Codex (`everyFile`, `prefer`, `exclude[].except`, `review.checklists`, registry
  filenames and interpreters), and it needs a `.seikika/results.json`. With Codex's profile it
  would miss those checks and checklists; on the Codex checkout it stops for want of a
  baseline. A full build ports them. Each is a table lookup or a glob match, so none is
  expected to change the cost much, but that was not measured.
- `bench.py` runs the binary once per sample path as a new process, 3 rounds per strategy,
  with `RESOLVE_SPIKE_TIMINGS=1` for the phase times; then it diffs every answer against a fresh
  run of `../resolve.py` and against the committed E4 answers, and times 8 cold Python calls.
- Release build: `codegen-units = 1`, thin LTO. Binary 3.36 MB. First build with dependencies
  17 s; a rebuild of the crate and its build script 8 s. Dependencies are pinned to the versions
  in the root `Cargo.lock` (`regex` 1.13.2, `serde_json` 1.0.154, `serde_norway` 0.9.42,
  `toml` 0.9.12).
- Machine: the same cloud container as E1–E4, warm page cache, nothing else running.

## Reproduce

```sh
L=$(mktemp -d)   # Linguist's rule files, tag v9.8.1 (not committed)
for f in languages heuristics vendor documentation; do
  curl -sSf -o $L/$f.yml https://raw.githubusercontent.com/github-linguist/linguist/v9.8.1/lib/linguist/$f.yml
done
cd experiments/language-resolution/rust-spike
LINGUIST_DIR=$L cargo build --release
cd ../../..   # the checkout root
experiments/language-resolution/rust-spike/target/release/resolve-spike . \
  experiments/language-resolution/profiles.yaml crates/seikika-cli/src/install.rs --json --units ancestors
python3 experiments/language-resolution/rust-spike/bench.py . $L   # writes rust-spike/results.json
```

`results.json` holds the timings, phase medians, parity counts and the Python cold reference.
