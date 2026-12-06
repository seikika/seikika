---
date: 2026-12-02
pr: 335
commit: 7b28fcd720
---

# Enterprise federation scenarios and the playground engine

Kind extensions, declared terms and the vocabulary checks (D01M8W1HS7H5R80QYAAWY2MXASE) were
verified at three levels from this checkout. `cargo test -p seikika-org` ran all 16 organization
scenarios (82 portals, 79 assertions) in under a second; each matched its reviewed summary, and
the catalog test now fails on an invalid portal or a record that fails to map unless an assertion
names it. That guard found two fixture mistakes (an unguarded optional field in `divisional` and
`functional` that silently dropped a record), fixed before commit. The harness found real gaps
while the scenarios were written: grouping portals without components were silently invalid, a
namespace first seen in one source lost per-field provenance, the near-name check went quiet once
any one spelling was declared, and a repeated unowned package definition read as a collision.
`cargo test -p seikika-cli --test org_full_stack` wrote nine scenario roots out as checkouts
(component portals, path-included packages, GitLab-style `record` fixtures) and required
`seikika validate --tree` and `seikika report --tree --fixtures` to reproduce the harness's
scores for every portal and its root vocabulary findings; all six tests passed.

The playground engine is `seikika-org-wasm` built for `wasm32-unknown-unknown` with Rust 1.97.0:
6.0 MB, 1.5 MB gzipped, one import. Node 22 evaluated all 16 scenarios with it in 14–173 ms each,
and the JSON was byte-identical to the native harness. jsonschema's `ahash` seeds through
getrandom, whose wasm backend needs wasm-bindgen post-processing; getrandom's documented `custom`
backend, selected in `.cargo/config.toml`, removed every wasm-bindgen import. The built site was
checked in Chromium (Playwright, 1440×1000 and 390×844): editing the `monorepo-components`
scenario to delete the web team's `terms` turned the strict root's collision into an error in the
Vocabulary tab, no page scrolled sideways at phone width, Escape then Tab left the editor, and the
console had no errors.

Limits: the organization-design sources were read as their primary web material and secondary
summaries, not the books in full (Team Topologies, Mintzberg, Galbraith, Goold & Campbell are cited
as books). The scenarios are fixtures, not observations of real organizations, and no agent or
operator trial has measured whether the playground shortens an operator's design loop. In this
container `seikika-api`'s `confine::a_confined_connector_cannot_read_a_sibling` fails because the
tests run as root; it fails identically on unmodified `main`.

The gallery that opens `/federation/` was checked in Chromium the same way: the "Matrix: craft ×
product" filter left one card and wrote `?shape=matrix` to the address, a search for "audit" left
the three-lines scenario, an unmatched search showed the empty-state link, `?shape=platform` on
load showed four, a click anywhere on a card opened its scenario, and neither theme nor the
390-pixel phone width scrolled sideways or logged a console error.

All 16 structures now name a full-stack squad (two or more layers each; twelve gained one in their
own terms, such as a growth squad in the consumer division or an orders squad in a brand) and were
run with 2, 8, 32 and 64 copies. Every copy validated and scored like its template, no existing
score moved, no vocabulary finding appeared and every view grew by exactly one squad per squad. At
64 squads the largest run had 133 portals and took 2.4 s in a debug build; in Chromium the release
WebAssembly build evaluated the acquisition at 20 squads in 115 ms and at 64 in 241 ms. The CLI
reproduced the harness's scores and findings for the acquisition at 12 squads and for version skew
and Spotify at 6, including squads that run their own portals. The test found that an extension's
map rule reading the identity connector created entities; derive now takes identity only from the
kind's own rules, and the reference portal's outputs are unchanged.
