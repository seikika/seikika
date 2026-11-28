# Catalog extension verification

## Performance and combined-main verification

Final review base is main `83a633f9f01eab75d8260695af8a1c02b47dd12c`, including PRs #183, #187 and #188. The timing and optimized distribution runs were made on the combined #187 baseline `b7c955db7f360bb629b1d5a7b8ed1c33260a8907`. The last rebase changed only upstream connector documentation, its site configuration and assessment metadata. The catalog and Rust runtime sources matched the measured tree. The catalog branch changes frontend embedding and the internal relationship-read algorithm. The connector SDKs and protocol come from main.

| Check | Combined build result |
| --- | --- |
| Chromium 156 and local OpenFGA, production portal assets | Live SSR, localized fields, keyboard controls, search audience and projections, two-viewer redaction, hosted Astro, late/invalid modules, standalone export and scoped accessibility passed. The new tests verified negotiated public asset contents, cache headers and incoming graph edges. |
| `SEIKIKA_TEST_BROWSER=webkit examples/catalog-ui-extensions/release-check.sh` | Type checks, builds, local fixture and WebKit 27.2 acceptance passed. The stock rebuild removed the example and a previously exported report stayed interactive. |
| Rust and package checks | 411 Rust tests passed. Clippy with warnings denied and formatting checks passed. Coupling reported 23 modules, 40 edges and zero findings. The locked Lighthouse test package audit reported zero known vulnerabilities. The Rust package file list includes the generated identity and gzip assets. |
| Hosted and stock regression checks | The custom portal heading was visible with JavaScript disabled on the Astro host. The CLI export stayed byte-identical after that title correction. Both browser suites passed; the stock portal/Pages smoke passed and all 356 Storybook views passed. |
| Differential API check | 126 complete fixture graph payloads matched after ignoring independent snapshot IDs. All 42 entity detail relation arrays matched across the two binaries. |
| Performance | See the per-route medians, sample ranges, budget misses and reproduction commands below. All services used local fixtures. |

[Performance results](performance/RESULTS.md) · [Lighthouse gate](performance/LIGHTHOUSE.md) · [Data framework research](performance/RESEARCH.md)

## Release-candidate rehearsal

After PR #183 was squash-merged at `924743da4b422d2e435b2bcd3af6383eaaecf3cf`, its tree matched the reviewed PR head. The extension commits were replayed once onto main at `89eb0a2fcd2ffe67151df43f2a062ebc8a1e497c`. All data and authentication checks below used local fixtures.

| Check on the release candidate | Result |
| --- | --- |
| `examples/catalog-ui-extensions/check.sh` with Chromium 156 and local OpenFGA | Four datetime and three registry unit tests passed. All three field widgets and all three layouts passed on the live entity route, hosted Astro route and CLI export. Holding the production extension chunk on either interactive host preserved default rendering and navigation. A declaration with a throwing property getter left the other targets usable. |
| `SEIKIKA_TEST_BROWSER=webkit examples/catalog-ui-extensions/release-check.sh` with Playwright WebKit 27.2 and local OpenFGA | The same acceptance tests passed. The previous build's export remained interactive after rebuilding the stock binary. The new live catalog and new export used the standard fields, and the embedded outputs contained no demo registration ID. |
| Accessibility and offline behavior | WebKit exposed a 1.81:1 contrast ratio on the UTC button in dark mode. The component now supplies foreground, background and focus colors from the host theme. Scoped axe checks reported zero serious or critical findings in light and dark on both tested engines. Each engine also opened the exported HTML in a fresh context with service workers blocked and made exactly one HTTP request across the entire interaction. |
| Public package consumption | Packed both npm workspace packages, installed their tarballs in a separate Astro project, type-checked the public SDK, built the resulting site and used the React toggle in Chromium. The example's locked npm dependency audit reported zero known advisories. |
| Workspace checks | Type checks and builds passed, as did 402 Rust tests, Clippy with warnings denied, reference-portal validation and 42 parity checks with zero mismatches. Coupling analysis covered 23 modules and 40 edges with zero findings. The existing federation browser parity test and stock Pages/portal smoke test passed. |
| Documentation | The documentation site built 81 pages, its CLI fingerprint matched, and the Storybook sweep passed all 356 views. The PR assessment probes passed for module coupling, report states (56 views) and SDK docs. The pilot records separate maintainer review obligations for coupling and the SDK. The Storybook sweep began on `b9a38a0f`; the subsequent rebase changed no Storybook or app sources on main. |

**Size of the reference fixture.** With the same fixture, the stock standalone report was 413,030 bytes and the three-framework example was 753,118 bytes. Their gzip sizes were 120,507 and 233,680 bytes respectively. These are measurements of this fixture. The optional module can be omitted or restricted to the frameworks actually needed by an operator.

**Runner coverage.** WebKit ran headless on Linux, using the pinned Playwright browser with the missing Debian runtime libraries staged locally. Firefox 159 started its parent process but its content process could not initialize inside the managed runner (`/proc/self/uid_map` was read-only). Firefox application tests are pending on a compatible runner. Direct file navigation remains unverified. The HTTP alternatives were also exercised with the review archive via Python and Vercel serve. The release rehearsal is available for an existing frontend CI job. Shared workflows and production systems were outside this change.

## Original PR verification

Checked on 2026-11-28 against PR #183, `codex/meets-campaign-progress`, at `cacad6d4089c2aea7495d89d889a739f13fca957`. The frontend runs on Node 24, Astro 7.4.13 and Vue 3.5.46. The private examples use React 19.3.1 and Svelte 5.59.2. Browser checks used Chromium 156 on Linux. All portal identities and data came from local fixtures.

| Check | Result |
| --- | --- |
| `examples/catalog-ui-extensions/check.sh` with `PLAYWRIGHT_CHROMIUM_EXECUTABLE` and `SEIKIKA_OPENFGA_BIN` set | Four datetime tests and two registry tests passed. The fixture validated with 29 messages and zero errors. The live entity route, Astro site and single-file HTML exercised three field components and three layout components each. |
| Direct entity and static document before client execution | The authorized live response included the entity heading and owner, with private/no-store caching. Chromium with JavaScript off displayed the heading on the live route and the JavaScript notice in the static report. |
| Browser behavior | Localized French date labels carried the language and machine-readable instant. Keyboard activation toggled UTC. Region assignment, desktop and phone grid columns, narrow-page overflow, hash navigation and component state reset passed. The scoped axe scan found zero serious or critical WCAG violations. |
| Failure and visibility | Duplicate IDs/selectors, unsupported versions, failed imports, throwing or async mounts and missing/removed slots restored host output. Aborted partial mounts cleaned up. Native scalar, null, list, link, provenance and redaction displays passed. Local OpenFGA distinguished two viewers of the same User email inside the Vue layout. |
| Offline and packaging | The actual `seikika report --fixtures -o html` worked with all subrequests blocked. The sibling client from `-o web` parsed as a classic script. A separate Astro project installed locally packed UI and report tarballs, type-checked an import from the public SDK, built and ran the React component in Chromium. |
| Standard build | Built with the registration variable unset and checked both embedded outputs for the demo IDs. None were present. `pnpm --filter @seikika/astro-report smoke` passed on that binary with local OpenFGA. |
| Workspace checks | `pnpm check`, `pnpm build`, `pnpm check:coupling` (23 modules, 40 internal edges, zero findings), `cargo test --locked --offline` (376 passed), `cargo clippy --all-targets --locked --offline -- -D warnings`, reference-portal validation and validation parity (42 checks, zero mismatches) passed. |
| Documentation and existing UI | `pnpm docs:build` built 81 pages. `pnpm storybook:probe` passed 89 stories at four viewport/theme combinations, 356 of 356. The existing Pages smoke and federation browser test passed. The SDK documentation audit reported zero undocumented items or reference gaps for the report package. |

The full docs/Storybook sweep, federation test and external package check ran on PR head `a04eac55`. The following PR commit changed only the site's CLI fingerprint. The fingerprint check, builds, primary acceptance suite, stock smoke and Rust checks were run on `cacad6d4`.

The managed browser blocked direct `file://` navigation. The offline browser check served the CLI's single HTML file on loopback and rejected every other resource request. Firefox, WebKit, a deployed portal and npm registry distribution were outside this run. The catalog client mounts after the shell, so the JavaScript checks exercise client rendering and interaction, with the server/static document checked separately.

The CI follow-on is one invocation of the example's `check.sh` in a frontend job with the workspace dependencies, Chromium and local OpenFGA available. The script builds its own fixture binary and leaves its generated assets in the checkout. A subsequent stock `pnpm build` and Cargo build restore the original configuration.
