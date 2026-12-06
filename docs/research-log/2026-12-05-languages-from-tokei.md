---
date: 2026-12-05
pr: 376
commit: a65a57606c
---

# Languages from tokei

`seikika-connector-tokei` links the tokei 15.0.0 library without its `cli` feature; the
`languages` package maps its records to `Language` and `CodeUnit`, and Seikika for Seikika relates
them to its crates, connectors, npm manifests, standard packages and plugins with kind extensions
(D01M92F2SKX621PH8DS7DBGBWTM, [language-statistics.md](../design/language-statistics.md)).

| Check | Result |
|---|---|
| Parity with the tool: `tokei . --output json` (tokei 15.0.0, `cargo install tokei --version 15.0.0 --locked`) against `seikika connector drive --kinds language --config '{"root":"."}'` on this checkout | 29 languages with files: files, code, comments and blanks equal for all 29. Embedded blocks (the CLI's `children`, summarised) equal for all 14 languages that have them |
| Speed: the same drive with S4S's units | 0.6 s wall clock for 32 language records over the whole checkout (debug build) |
| `cargo test -p seikika-connector-tokei` | 7 tests: counts, excludes anchored at the root, embedded blocks, code share, units, `types`, unknown ids, config errors, capabilities |
| `seikika connector test --name tokei --portal packages/languages/tests` and `--portal .seikika` | 12 passed, 0 failed each: register, resync of both kinds with `snapshot_complete`, scoped refresh, `not_found`, idempotent refresh, cancel |
| `seikika test packages/languages/tests` | 8 passed over `tests/fixtures/tokei.ndjson`, which is the connector's own output for a sample monorepo (services, a library, docs, a vendored and a fixture directory excluded) |
| `seikika test .seikika` | 214 passed; four new cases cover every `Language` and `CodeUnit` field and both `s4s` extensions |
| Relations in `seikika report … -o web` | Package fixture: every `CodeUnit` → `Language` edge resolves both ways. S4S fixture: `crate:seikika-derive` has inbound `usedByCrate` from `language:rust` and `language:toml`, and `measuresCrate` from its code unit |
| `pnpm --silent verify:package languages` | manifest, validate, fixtures, site-build and browser stages pass (with `PLAYWRIGHT_CHROMIUM_EXECUTABLE` set to the container's Chromium, after `node npm/site/scripts/federation-data.mjs`, which needed `rustup target add wasm32-unknown-unknown`) |
| Connector guide journey (`checkConnectorGuides` from `npm/report-ui/scripts/connector-guides.mjs`) on `astro build` output | Passes with the tokei guide in the directory and sidebar |
| `seikika skills check .seikika/writing-skill.json` on the six new pages | gold on each |

Screenshots: `npm/site/public/connectors/screens/tokei.png` and
`npm/site/public/packages/screens/languages.png`, from the capture entries added to
`connector-captures.mjs` and `package-captures.mjs`, run alone so the other screenshots stay as
they were.

What tokei brought: `term_size` (RUSTSEC-2020-0163) and, at build time through `tera`,
`chrono-tz-build` (RUSTSEC-2026-0559), both informational unmaintained notices, ignored in
`osv-scanner.toml` with reasons; and `thiserror` 1.0.69 through `table_formatter`, waived on
`maintainer-dependency/one-version`. tokei 13.0.0 and 14.0.0 have the same unconditional
dependencies, so an older release would not avoid them.

Workers Builds (PR preview) failed on the first push (#376). `examples/cloudflare-containers/stage.sh`
copies a fixed list of binaries beside `seikika` and then runs the S4S report, which now starts
`seikika-connector-tokei`. Reproduced locally from a directory with only the listed binaries:
`error: connector tokei: cannot start seikika-connector-tokei` (exit 2). With the connector staged
the same command passes with no regressions. `scripts/self-portal.sh` builds it too.
